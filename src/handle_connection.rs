// imports
use std::{
    path::Path,
    fs,
    io::{BufReader, prelude::*},
    net::TcpStream,
    time::Duration,
};

use crate::compile_latex;

// RESOURCES
//
// the content of our main HTML page
const HTML_BYTES: &'static [u8] = include_bytes!("main.html");
// the content of our site icon
const FAVICON_BYTES: &'static [u8] = include_bytes!("favicon.svg");
// the content of our 404 HTML page
const NOT_FOUND_BYTES: &'static [u8] = include_bytes!("404.html");

// thread logic
pub fn handle_connection(
    mut stream: TcpStream,
    file_path: &Path,
    directory_path: &Path,
    interval: f32,
    do_verbose_output: bool
) {
    // get the request
    let buffer_reader: BufReader<&TcpStream> = BufReader::new(&stream);
    let request_line = buffer_reader.lines().next().unwrap().unwrap();
    let request: &str = request_line.split_whitespace().nth(1).unwrap();
    let path: &str = request.split("?").next().unwrap();

    if do_verbose_output {
        println!("\nPacket received:\n================\n{request_line}\n================");
    }

    // handle the request
    match path {
        "/" => {
            // main page
            send_http! {
                stream,
                do_verbose_output,
                "HTTP/1.1 200 OK",
                "Content-Type: text/html; charset=utf-8",
                HTML_BYTES
            };
        }
        "/document.pdf" => {
            // our (hopefully) compiled document
            let content = fs::read(directory_path.join(Path::new("document.pdf"))).unwrap();
            send_http! {
                stream,
                do_verbose_output,
                "HTTP/1.1 200 OK",
                "Content-Type: application/pdf",
                "Content-Disposition: inline",
                content
            };
        }
        "/favicon.svg" => {
            // icon for browser tab
            send_http! {
                stream,
                do_verbose_output,
                "HTTP/1.1 200 OK",
                "Content-Type: image/svg+xml",
                FAVICON_BYTES
            };
        }
        "/events" => {
            // event stream (long HTTP response)
            // send headers
            send_http! {
                stream,
                do_verbose_output,
                "HTTP/1.1 200 OK",
                "Content-Type: text/event-stream",
                "Cache-Control: no-cache",
                "Connection: keep-alive"
            };

            // get inital time
            let mut timestamp = fs::metadata(file_path).unwrap().modified().unwrap();
            loop {
                // check if document has updated
                let last_modified = fs::metadata(file_path).unwrap().modified().unwrap();
                // if modified since last, re-compile and update client
                if last_modified > timestamp {
                    timestamp = last_modified;
                    // attempt to re-compile
                    compile_latex(&file_path, &directory_path, do_verbose_output);
                    // update client
                    if stream.write_all(b"data: updated\n\n").is_err() {
                        break; // client shut down for some reason
                    }
                } else {
                    if stream.write_all(b": keepalive\n\n").is_err() {
                        break; // client shut down for some reason
                    }
                }
                // no need to spam-check
                std::thread::sleep(Duration::from_secs_f32(interval));
            }
        }
        _ => {
            // anything else
            send_http! {
                stream,
                do_verbose_output,
                "HTTP/1.1 404 Not Found",
                "Content-Type: text/html; charset=utf-8",
                NOT_FOUND_BYTES
            };
        }
    }
}
