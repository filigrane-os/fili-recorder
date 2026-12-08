// Recording one window: niri only gives the image of a single window through its screencast service (the D-Bus interface
// of Mutter), as a PipeWire stream, which wf-recorder cannot read. The stream lives as long as the D-Bus connection that
// asked for it, so this runs as a process of its own (`fili-recorder capture-window`), with GStreamer encoding the image.
use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, Value};

const SERVICE: &str = "org.gnome.Mutter.ScreenCast";

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

/// The GStreamer pipeline of a stream: 30 images a second, at the size the window had at the start (a resized window is
/// fitted in it, a video cannot change size on the way).
pub fn pipeline(node: u32, width: u32, height: u32, vaapi: bool, out: &str) -> Vec<String> {
    // niri gives the image in the memory of the video chip (DMA-BUF): vapostproc takes it first, whatever comes after
    let encode = if vaapi {
        format!("vapostproc add-borders=true ! video/x-raw(memory:VAMemory),format=NV12,width={width},height={height} ! videorate ! video/x-raw(memory:VAMemory),framerate=30/1 ! queue ! vah264lpenc")
    } else {
        format!("vapostproc ! video/x-raw,format=I420 ! videoscale add-borders=true ! video/x-raw,width={width},height={height} ! videorate ! video/x-raw,framerate=30/1 ! queue ! openh264enc bitrate=8000000")
    };
    let text = format!("pipewiresrc path={node} do-timestamp=true keepalive-time=100 ! {encode} ! h264parse ! matroskamux ! filesink");
    let mut args = vec!["-q".to_string(), "-e".to_string()];
    args.extend(text.split(' ').map(String::from));
    args.push(format!("location={out}"));
    args
}

/// `capture-window ID WIDTH HEIGHT FILE`: films the window until SIGINT.
pub fn run(args: &[String]) -> Result<(), String> {
    let [id, width, height, out] = args else { return Err("usage: capture-window ID WIDTH HEIGHT FILE".into()) };
    let number = |s: &String| s.parse::<u64>().map_err(|_| format!("{s}: not a number"));
    let (id, width, height) = (number(id)?, number(width)? as u32, number(height)? as u32);
    // SAFETY: the handler only writes an atomic
    unsafe {
        libc::signal(libc::SIGINT, on_stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
        libc::signal(libc::SIGTERM, on_stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }
    let bus = |e: zbus::Error| format!("screencast of niri: {e}");
    let connection = Connection::session().map_err(bus)?;
    let root = Proxy::new(&connection, SERVICE, "/org/gnome/Mutter/ScreenCast", SERVICE).map_err(bus)?;
    let session: OwnedObjectPath = root.call("CreateSession", &(HashMap::<&str, Value>::new(),)).map_err(bus)?;
    let session = Proxy::new(&connection, SERVICE, session, "org.gnome.Mutter.ScreenCast.Session").map_err(bus)?;
    // cursor-mode 1: the pointer is part of the image
    let wanted: HashMap<&str, Value> = [("window-id", Value::from(id)), ("cursor-mode", Value::from(1u32))].into();
    let stream: OwnedObjectPath = session.call("RecordWindow", &(wanted,)).map_err(bus)?;
    let stream = Proxy::new(&connection, SERVICE, stream, "org.gnome.Mutter.ScreenCast.Stream").map_err(bus)?;
    let mut added = stream.receive_signal("PipeWireStreamAdded").map_err(bus)?;
    session.call::<_, _, ()>("Start", &()).map_err(bus)?;
    let node: u32 = added.next().ok_or("niri gave no stream")?.body().deserialize().map_err(bus)?;

    for vaapi in [true, false] {
        let mut command = Command::new("gst-launch-1.0");
        command.args(pipeline(node, width, height, vaapi, out)).stdin(Stdio::null()).stdout(Stdio::null());
        // SAFETY: prctl is async-signal-safe; the encoder must not outlive this process
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGINT);
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(|e| format!("gst-launch-1.0: {e} (package gstreamer1)"))?;
        let mut ran = 0;
        let status = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break status;
            }
            if STOP.swap(false, Ordering::SeqCst) {
                // SAFETY: the child is not reaped yet, its pid is still its own
                unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
                let _ = child.wait();
                let _ = session.call::<_, _, ()>("Stop", &());
                return Ok(());
            }
            sleep(Duration::from_millis(100));
            ran += 1;
        };
        // Quit at once: try the software encoder
        if ran > 10 {
            return Err(format!("the capture of the window stopped ({status})"));
        }
    }
    Err("the window could not be encoded".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pipeline_reads_the_stream_and_keeps_one_size() {
        let a = pipeline(42, 800, 600, true, "/a b/v.mkv");
        assert!(a.contains(&"path=42".to_string()));
        assert!(a.contains(&"video/x-raw(memory:VAMemory),format=NV12,width=800,height=600".to_string()));
        // The path keeps its spaces: it is one argument
        assert_eq!(a.last().unwrap(), "location=/a b/v.mkv");
        assert!(pipeline(1, 2, 2, false, "x").contains(&"openh264enc".to_string()));
    }
}
