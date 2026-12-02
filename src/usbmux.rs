// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.
//
// Pure-Rust usbmuxd client (127.0.0.1:27015 on Windows when Apple Mobile Device Service runs).
// Speaks Apple's usbmuxd plist protocol (version=1, message=8) for ListDevices and Connect,
// plus spawns lightweight local TCP forwarders so no external iproxy.exe is needed.

use crate::models::UsbDeviceInfo;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub const USBMUXD_ADDR: &str = "127.0.0.1:27015";
const USBMUX_PROTOCOL_PLIST: u32 = 1;
const USBMUX_MSG_PLIST: u32 = 8;

/// Encodes a usbmuxd header + XML plist payload.
pub fn encode_plist_packet(tag: u32, plist_xml: &str) -> Vec<u8> {
    let body = plist_xml.as_bytes();
    let total_len = 16u32 + body.len() as u32;
    let mut buf = Vec::with_capacity(total_len as usize);
    buf.extend_from_slice(&total_len.to_le_bytes());
    buf.extend_from_slice(&USBMUX_PROTOCOL_PLIST.to_le_bytes());
    buf.extend_from_slice(&USBMUX_MSG_PLIST.to_le_bytes());
    buf.extend_from_slice(&tag.to_le_bytes());
    buf.extend_from_slice(body);
    buf
}

fn send_plist_request(stream: &mut TcpStream, tag: u32, plist_xml: &str) -> io::Result<String> {
    let packet = encode_plist_packet(tag, plist_xml);
    stream.write_all(&packet)?;
    stream.flush()?;

    let mut hdr = [0u8; 16];
    stream.read_exact(&mut hdr)?;
    let total_len = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
    if !(16..=2 * 1024 * 1024).contains(&total_len) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid usbmuxd packet length: {total_len}"),
        ));
    }

    let body_len = total_len - 16;
    let mut body = vec![0u8; body_len];
    stream.read_exact(&mut body)?;
    Ok(String::from_utf8_lossy(&body).to_string())
}

pub fn is_usbmuxd_reachable() -> bool {
    let addr: SocketAddr = match USBMUXD_ADDR.parse() {
        Ok(a) => a,
        Err(_) => return false,
    };
    TcpStream::connect_timeout(&addr, Duration::from_millis(350)).is_ok()
}

/// Queries connected iOS devices over usbmuxd (127.0.0.1:27015).
pub fn list_devices() -> io::Result<Vec<UsbDeviceInfo>> {
    let addr: SocketAddr = USBMUXD_ADDR
        .parse()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(600))?;
    stream.set_read_timeout(Some(Duration::from_millis(1200)))?;
    stream.set_write_timeout(Some(Duration::from_millis(1200)))?;

    let req = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>MessageType</key>
    <string>ListDevices</string>
    <key>ClientVersionString</key>
    <string>Ds4nKeymapper/1.0</string>
    <key>ProgName</key>
    <string>ds4n-ios-keymapper</string>
</dict>
</plist>"#;

    let xml = send_plist_request(&mut stream, 1, req)?;
    Ok(parse_device_list_xml(&xml))
}

/// Parses Apple XML plist output from `ListDevices` without pulling in an XML dependency.
pub fn parse_device_list_xml(xml: &str) -> Vec<UsbDeviceInfo> {
    let mut devices = Vec::new();
    let mut cursor = xml;

    while let Some(props_start) = cursor.find("<key>Properties</key>") {
        let after_props = &cursor[props_start..];
        let dict_start = match after_props.find("<dict>") {
            Some(i) => i + 6,
            None => break,
        };
        let dict_slice = &after_props[dict_start..];
        let dict_end = match dict_slice.find("</dict>") {
            Some(i) => i,
            None => break,
        };
        let block = &dict_slice[..dict_end];

        let device_id = extract_plist_value(block, "DeviceID", "integer")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        let udid = extract_plist_value(block, "SerialNumber", "string")
            .unwrap_or_else(|| "Unknown-UDID".to_string());
        let connection_type = extract_plist_value(block, "ConnectionType", "string")
            .unwrap_or_else(|| "USB".to_string());

        if device_id > 0 {
            devices.push(UsbDeviceInfo {
                device_id,
                udid,
                connection_type,
            });
        }

        cursor = &dict_slice[dict_end + 7..];
    }

    // Prefer USB connections first and deduplicate by device_id
    devices.sort_by_key(|d| if d.connection_type == "USB" { 0 } else { 1 });
    let mut seen = std::collections::HashSet::new();
    devices.retain(|d| seen.insert(d.device_id));

    devices
}

fn extract_plist_value(block: &str, key: &str, value_tag: &str) -> Option<String> {
    let key_marker = format!("<key>{key}</key>");
    let idx = block.find(&key_marker)?;
    let rest = &block[idx + key_marker.len()..];
    let open_tag = format!("<{value_tag}>");
    let close_tag = format!("</{value_tag}>");
    let start = rest.find(&open_tag)? + open_tag.len();
    let end = rest[start..].find(&close_tag)?;
    Some(rest[start..start + end].trim().to_string())
}

/// Opens a direct tunneled TCP connection through usbmuxd to a port on the iOS device.
pub fn connect_device_port(device_id: i64, device_port: u16) -> io::Result<TcpStream> {
    let addr: SocketAddr = USBMUXD_ADDR
        .parse()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    // usbmuxd expects PortNumber in network byte order (big-endian) represented as a decimal integer.
    let swapped_port = device_port.to_be();
    let req = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>MessageType</key>
    <string>Connect</string>
    <key>DeviceID</key>
    <integer>{device_id}</integer>
    <key>PortNumber</key>
    <integer>{swapped_port}</integer>
    <key>ClientVersionString</key>
    <string>Ds4nKeymapper/1.0</string>
    <key>ProgName</key>
    <string>ds4n-ios-keymapper</string>
</dict>
</plist>"#
    );

    let xml = send_plist_request(&mut stream, 2, &req)?;
    let result_code = extract_plist_value(&xml, "Number", "integer")
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(-1);

    if result_code == 0 {
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)?;
        Ok(stream)
    } else {
        Err(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            format!("usbmuxd Connect to port {device_port} returned code {result_code}"),
        ))
    }
}

/// Manages background TCP local forwarders (e.g. 127.0.0.1:18100 -> iOS:8100).
pub struct PortForwarderHandle {
    running: Arc<AtomicBool>,
    pub device_id: i64,
}

impl PortForwarderHandle {
    pub fn start(device_id: i64, local_port: u16, device_port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", local_port))?;
        listener.set_nonblocking(true)?;
        let running = Arc::new(AtomicBool::new(true));
        let running_bg = Arc::clone(&running);

        thread::spawn(move || {
            while running_bg.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((client, _)) => {
                        thread::spawn(move || {
                            // CRITICAL on Windows WinSock2: accepted sockets inherit non-blocking mode from listener!
                            let _ = client.set_nonblocking(false);
                            let _ = client.set_nodelay(true);
                            if let Ok(ios_stream) = connect_device_port(device_id, device_port) {
                                let _ = ios_stream.set_nonblocking(false);
                                let _ = ios_stream.set_nodelay(true);
                                let _ = proxy_bidirectional(client, ios_stream);
                            }
                        });
                    }
                    Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self { running, device_id })
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for PortForwarderHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn proxy_bidirectional(mut a: TcpStream, mut b: TcpStream) -> io::Result<()> {
    let mut a_clone = a.try_clone()?;
    let mut b_clone = b.try_clone()?;

    let t1 = thread::spawn(move || {
        let _ = io::copy(&mut a, &mut b_clone);
        let _ = b_clone.shutdown(std::net::Shutdown::Write);
    });
    let _ = io::copy(&mut b, &mut a_clone);
    let _ = a_clone.shutdown(std::net::Shutdown::Write);
    let _ = t1.join();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_plist_packet_header() {
        let xml = "<plist/>";
        let pkt = encode_plist_packet(42, xml);
        assert_eq!(pkt.len(), 16 + xml.len());
        let len = u32::from_le_bytes([pkt[0], pkt[1], pkt[2], pkt[3]]);
        let proto = u32::from_le_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
        let msg = u32::from_le_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]);
        let tag = u32::from_le_bytes([pkt[12], pkt[13], pkt[14], pkt[15]]);
        assert_eq!(len as usize, pkt.len());
        assert_eq!(proto, 1);
        assert_eq!(msg, 8);
        assert_eq!(tag, 42);
    }

    #[test]
    fn test_parse_device_list_xml() {
        let sample = r#"
        <plist version="1.0">
        <dict>
            <key>DeviceList</key>
            <array>
                <dict>
                    <key>MessageType</key>
                    <string>Attached</string>
                    <key>Properties</key>
                    <dict>
                        <key>ConnectionType</key>
                        <string>USB</string>
                        <key>DeviceID</key>
                        <integer>3</integer>
                        <key>SerialNumber</key>
                        <string>00008110-001A2B3C4D5E</string>
                    </dict>
                </dict>
            </array>
        </dict>
        </plist>"#;

        let devs = parse_device_list_xml(sample);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].device_id, 3);
        assert_eq!(devs[0].udid, "00008110-001A2B3C4D5E");
        assert_eq!(devs[0].connection_type, "USB");
    }

    #[test]
    #[ignore = "Requires live connected iPhone running WDA on USB"]
    fn test_live_iphone_port_forwarder_wda_and_mjpeg() {
        let devs = list_devices().expect("usbmuxd list_devices failed");
        assert!(!devs.is_empty(), "No iPhone detected");
        let dev_id = devs[0].device_id;
        let _fwd_wda = PortForwarderHandle::start(dev_id, 28100, 8100).unwrap();
        let _fwd_mjpeg = PortForwarderHandle::start(dev_id, 29100, 9100).unwrap();

        let resp = ureq::get("http://127.0.0.1:28100/status")
            .call()
            .expect("Forwarded WDA /status failed");
        assert_eq!(resp.status(), 200);

        let stream = crate::wda_client::MjpegStreamHandle::start(
            29100,
            crate::models::ConnectionMode::UsbWda,
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(6);
        let mut decoded = false;
        while std::time::Instant::now() < deadline {
            let guard = stream.latest_frame.lock().unwrap();
            if guard.frame_count > 0 && guard.width > 0 && guard.height > 0 {
                println!(
                    "LIVE MJPEG FRAME DECODED: {}x{} (frames={})",
                    guard.width, guard.height, guard.frame_count
                );
                decoded = true;
                break;
            }
            drop(guard);
            thread::sleep(Duration::from_millis(50));
        }
        assert!(decoded, "Did not receive/decode any MJPEG frame within 6s");
    }
}
