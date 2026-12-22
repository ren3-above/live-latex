use std::{
    env, fs,
    io::{BufReader, prelude::*},
    net::{TcpListener, TcpStream},
    time::Duration,
};

use threadpool::ThreadPool;
use webbrowser;

#[macro_use]
mod utils;
use utils::compile_latex;

const MAXIMUM_THREAD_COUNT: usize = 4;

fn main() {
    // options
    let mut interval = 1.0;
    let mut file_path = "".to_string();
    let mut directory_path = "".to_string();

    // get user input
    for (index, argument) in env::args().enumerate() {
        match argument.as_str() {
            "-h" | "--help" => {
                println!("[help message]");
            }
            "-i" | "--interval" => {
                interval = env::args()
                    .nth(index + 1)
                    .expect("Flag '-i' or '--interval' implied non-existent argument!")
                    .parse()
                    .expect("Failed to parse argument as number!");
            }
            "-f" | "--file-path" => {
                file_path = env::args()
                    .nth(index + 1)
                    .expect("Flag '-f' or '--file-path' implied non-existent argument!")
            }
            "-d" | "--directory-path" => {
                directory_path = env::args()
                    .nth(index + 1)
                    .expect("Flag '-d' or '--directory-path' implied non-existent argument!")
            }
            _ => (),
        }
    }

    // a file must be provided
    assert!(file_path != "", "A file path is required!");

    // determine where our compilation output should go
    if directory_path != "" {
        println!("Server opened at: {directory_path}");
        // open a directory and move resources
    } else {
        // create temporary directory
    }

    // attempt to compile for user immediately
    compile_latex(&file_path);

    // attempt to open the browser, exit if failed
    if webbrowser::open("http://127.0.0.1:52839").is_err() {
        eprintln!("Failed to open web browser!");
        println!("Go to 'https://127.0.0.1:52839' on your browser manually to see your document");
    }

    // create TCP listener (port is LaTeX in phonepad)
    let listener =
        TcpListener::bind("127.0.0.1:52839").expect("Couldn't bind to '127.0.0.1' on port 52839!");

    // one stream will be for events, so we need at least two threads at a time
    assert!(MAXIMUM_THREAD_COUNT >= 2);
    let thread_pool = ThreadPool::new(MAXIMUM_THREAD_COUNT);

    // handle client requests
    for stream in listener.incoming() {
        if let Ok(stream) = stream {
            let path = file_path.clone();
            thread_pool.execute(move || handle_connection(stream, path, interval));
        } else if let Err(error) = stream {
            eprintln!("Unable to handle stream: {}", error);
        }
    }
}

// thread logic
fn handle_connection(mut stream: TcpStream, file_path: String, interval: f32) {
    // get the request
    let buffer_reader: BufReader<&TcpStream> = BufReader::new(&stream);
    let request_line = buffer_reader.lines().next().unwrap().unwrap();
    let request: &str = request_line.split_whitespace().nth(1).unwrap();
    let path: &str = request.split("?").next().unwrap();

    // handle the request
    match path {
        "/" => {
            // main page
            let content = fs::read("main.html").unwrap();
            send_http! {
                stream,
                "HTTP/1.1 200 OK",
                "Content-Type: text/html; charset=utf-8",
                content
            };
        }
        "/document.pdf" => {
            // our (hopefully) compiled document
            let content = fs::read("document.pdf").unwrap();
            send_http! {
                stream,
                "HTTP/1.1 200 OK",
                "Content-Type: application/pdf",
                "Content-Disposition: inline",
                content
            };
        }
        "/favicon.svg" => {
            // icon for browser tab
            let content = fs::read("favicon.svg").unwrap();
            send_http! {
                stream,
                "HTTP/1.1 200 OK",
                "Content-Type: image/svg+xml",
                content
            };
        }
        "/events" => {
            // event stream (long HTTP response)
            // send headers
            send_http! {
                stream,
                "HTTP/1.1 200 OK",
                "Content-Type: text/event-stream",
                "Cache-Control: no-cache",
                "Connection: keep-alive"
            };

            // get inital time
            let mut timestamp = fs::metadata(&file_path).unwrap().modified().unwrap();
            loop {
                // check if document has updated
                let last_modified = fs::metadata(&file_path).unwrap().modified().unwrap();
                // if modified since last, re-compile and update client
                if last_modified > timestamp {
                    timestamp = last_modified;
                    // attempt to re-compile
                    compile_latex(&file_path);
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
            // soft 404
            let content = fs::read("404.pdf").unwrap();
            send_http! {
                stream,
                "HTTP/1.1 200 OK",
                "Content-Type: application/pdf",
                "Content-Disposition: inline",
                content
            };
        }
    }
}
