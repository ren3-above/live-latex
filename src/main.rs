use std::{
    env, fs, io,
    io::{BufReader, prelude::*},
    net::{TcpListener, TcpStream},
    sync::mpsc,
    time::Duration,
};

use tempdir::TempDir;
use threadpool::ThreadPool;
use webbrowser;

#[macro_use]
mod utils;
use utils::compile_latex;
use utils::handle_input;

const MAXIMUM_THREAD_COUNT: usize = 4;

// resources
const HTML_BYTES: &'static [u8] = include_bytes!("main.html");
const FAVICON_BYTES: &'static [u8] = include_bytes!("favicon.svg");
const NOTFOUND_BYTES: &'static [u8] = include_bytes!("404.html");

fn main() {
    // options
    // interval in seconds between checking the document
    let mut interval = 1.0;
    // the path to the LaTeX document
    let mut file_path = "".to_string();
    // the path to the directory where compilation is output
    let mut directory_path = "".to_string();

    // get command line arguments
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
                let current_directory = env::current_dir().unwrap().to_str().unwrap().to_string();
                let relative_file_path = env::args()
                    .nth(index + 1)
                    .expect("Flag '-f' or '--file-path' implied non-existent argument!");
                file_path = format! {"{current_directory}/{relative_file_path}"};
                // FIXME ^this is probably platform specific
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

    // create temporary directory
    let temp_dir = TempDir::new("live-latex").expect("Could not create output directory!");

    // determine where our compilation output should go
    if directory_path != "" {
        // open a directory
        if let Err(error) = fs::create_dir_all(&directory_path) {
            panic!("Unable open directory: {}", error);
        }
    } else {
        directory_path = temp_dir.path().to_str().unwrap().to_string();
    }

    // attempt to compile for user immediately
    compile_latex(&file_path, &directory_path);

    // attempt to open the browser, exit if failed
    if webbrowser::open("http://127.0.0.1:52839").is_err() {
        eprintln!("Failed to open web browser!");
        println!("Go to 'https://127.0.0.1:52839' on your browser manually to see your document");
    }

    // create TCP listener (port is LaTeX in phonepad)
    let listener =
        TcpListener::bind("127.0.0.1:52839").expect("Couldn't bind to '127.0.0.1' on port 52839!");
    listener.set_nonblocking(true).unwrap();

    // one stream will be for events, so we need at least two threads at a time
    assert!(MAXIMUM_THREAD_COUNT >= 2);
    let thread_pool = ThreadPool::new(MAXIMUM_THREAD_COUNT);

    let (tx, rx) = mpsc::channel();
    thread_pool.execute(|| handle_input(tx));

    // handle client requests
    'listening: for result in listener.incoming() {
        match result {
            Ok(stream) => {
                let in_path = file_path.clone();
                let out_path = directory_path.clone();
                thread_pool.execute(move || handle_connection(stream, in_path, out_path, interval));
            }
            Err(ref error) if error.kind() == io::ErrorKind::WouldBlock => {
                if let Ok(user_quit) = rx.try_recv()
                    && user_quit == true
                {
                    println!("{user_quit}");
                    break 'listening;
                } else {
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            Err(error) => {
                eprintln!("Couldn't handle stream: {error}");
            }
        }
    }

    temp_dir.close().expect(
        "Failed to remove temporary output directory, check your system temporary directory!",
    );
}

// thread logic
fn handle_connection(
    mut stream: TcpStream,
    file_path: String,
    directory_path: String,
    interval: f32,
) {
    // get the request
    let buffer_reader: BufReader<&TcpStream> = BufReader::new(&stream);
    let request_line = buffer_reader.lines().next().unwrap().unwrap();
    let request: &str = request_line.split_whitespace().nth(1).unwrap();
    let path: &str = request.split("?").next().unwrap();

    // handle the request
    match path {
        "/" => {
            // main page
            send_http! {
                stream,
                "HTTP/1.1 200 OK",
                "Content-Type: text/html; charset=utf-8",
                HTML_BYTES
            };
        }
        "/document.pdf" => {
            // our (hopefully) compiled document
            let content = fs::read(format!("{directory_path}/document.pdf")).unwrap();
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
            send_http! {
                stream,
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
                    compile_latex(&file_path, &directory_path);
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
                "HTTP/1.1 404 Not Found",
                "Content-Type: text/html; charset=utf-8",
                NOTFOUND_BYTES
            };
        }
    }
}
