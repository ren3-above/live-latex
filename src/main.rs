// imports
use std::{env, fs, io, net::TcpListener, path::PathBuf, sync::mpsc, time::Duration};

#[macro_use]
mod utils;
use utils::compile_latex;
use utils::handle_input;

mod handle_connection;
use handle_connection::handle_connection;

// crates
use tempdir::TempDir;
use threadpool::ThreadPool;
use webbrowser;

// maximum number of server threads (minimum 3)
const MAXIMUM_THREAD_COUNT: usize = 4;

fn main() {
    // CLI OPTIONS
    //
    // interval in seconds between checking the document
    let mut interval = 1.0;
    // the path to the LaTeX document
    let mut file_path = PathBuf::new();
    // the path to the directory where compilation is output
    let mut directory_path = PathBuf::new();

    // get command line arguments
    for (index, argument) in env::args().enumerate() {
        match argument.as_str() {
            "-h" | "--help" => {
                println!("[help message]");
            }
            "-i" | "--interval" => {
                // set interval to next item
                interval = env::args()
                    .nth(index + 1)
                    .expect("Flag '-i' or '--interval' implied non-existent argument!")
                    .parse()
                    .expect("Failed to parse argument as number!");
            }
            "-f" | "--file-path" => {
                // get current directory
                let current_directory = env::current_dir().unwrap();
                // get file path
                let given_file_path = env::args()
                    .nth(index + 1)
                    .expect("Flag '-f' or '--file-path' implied non-existent argument!");

                // set file path to the concatenated paths
                file_path = PathBuf::new()
                    .join(current_directory)
                    .join(given_file_path);
            }
            "-d" | "--directory-path" => {
                 // get current directory
                let current_directory = env::current_dir().unwrap();
                // get directory path
                let given_directory_path = env::args()
                    .nth(index + 1)
                    .expect("Flag '-d' or '--directory-path' implied non-existent argument!");

                // set directory path to the concatenated paths
                directory_path = PathBuf::new()
                    .join(current_directory)
                    .join(given_directory_path);
            }
            _ => (),
        }
    }

    // a file must be provided
    assert!(file_path != PathBuf::new(), "A file path is required!");

    // PATH MANAGEMENT
    //
    // create temporary directory
    let temp_dir = TempDir::new("live-latex").expect("Could not create output directory!");

    // determine where our compilation output should go
    if directory_path != PathBuf::new() {
        // open a directory
        if let Err(error) = fs::create_dir_all(&directory_path) {
            panic!("Unable open directory: {}", error);
        }
    } else {
        // let our output go to the temporary directory
        directory_path = temp_dir.path().to_path_buf();
    }

    // INITIAL SETUP
    //
    // attempt to compile for user immediately
    compile_latex(&file_path, &directory_path);

    // attempt to open the browser, exit if failed
    if webbrowser::open("http://127.0.0.1:52839").is_err() {
        eprintln!("Failed to open web browser!");
        println!("Go to 'https://127.0.0.1:52839' on your browser manually to see your document");
    }

    // SERVER SETUP
    //
    // create TCP listener (port is LaTeX in phonepad)
    let listener =
        TcpListener::bind("127.0.0.1:52839").expect("Couldn't bind to '127.0.0.1' on port 52839!");
    // allows us to check for user input while handling streams
    listener.set_nonblocking(true).unwrap();

    // one thread will be for events, another for user input, so we need at least three threads at a time
    assert!(MAXIMUM_THREAD_COUNT >= 3);
    // create thread pool
    let thread_pool = ThreadPool::new(MAXIMUM_THREAD_COUNT);

    // user input thread
    let (transmitter, receiver) = mpsc::channel();
    thread_pool.execute(|| handle_input(transmitter));

    // SERVER
    //
    // handle client requests
    'listening: for result in listener.incoming() {
        match result {
            // stream from client
            Ok(stream) => {
                // send stream and options to thread
                let in_path = file_path.clone();
                let out_path = directory_path.clone();
                thread_pool
                    .execute(move || handle_connection(stream, &in_path, &out_path, interval));
            }
            // no (unhandled) stream from client at this time
            Err(ref error) if error.kind() == io::ErrorKind::WouldBlock => {
                // check if user input thread has sent a quit message
                if let Ok(user_quit) = receiver.try_recv()
                    && user_quit == true
                {
                    break 'listening; // stop handling client requests
                } else {
                    // we don't want to use too much of the CPU checking
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            // some real IO error, no need to panic
            Err(error) => {
                eprintln!("Couldn't handle stream: {error}");
            }
        }
    }

    // CLEAN-UP
    //
    // explicitly close temporary directory
    temp_dir.close().expect(
        "Failed to remove temporary output directory, check your system temporary directory!",
    );
}
