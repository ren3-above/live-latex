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
// where our server with open, port is LaTeX in phone pad
const URL: &str = "http://127.0.0.1:52839";
// current version
const VERSION_NUMBER: &str = "v0.1";
// default interval
const DEFAULT_INTERVAL: f32 = 1.0;
// live-latex -h | --help output
const HELP_MESSAGE: &str =
"Live LaTeX, provides auto compilation of LaTeX documents and a web server to view them.

Usage:
    live-latex file_path [options]
    live-latex -h | --help
    live-latex --version

Options:
    -h, --help                      Show this screen.
    --version                       Show version.
    -v, --verbose                   Enable verbose output.
    -d <path>, --directory <path>   Set custom compilation output directory.
    -i <secs>, --interval  <secs>   Set interval, in seconds, for checking file changes [default: 1.0].

Report bugs to:             ren3_above@protonmail.com
Hosted on Microsoft GitHub: https://github.com/ren3-above/live-latex";

fn main() {
    // CLI ARGUMENTS
    //
    // get current directory
    let current_directory = env::current_dir().unwrap();
    // get LaTeX file path
    let given_file_path = env::args().nth(1).expect("A file path is required!");
    let file_path = PathBuf::new().join(current_directory).join(given_file_path);

    // CLI OPTIONS
    //
    // interval in seconds between checking the document
    let mut interval = DEFAULT_INTERVAL;
    // the path to the directory where compilation is output
    let mut directory_path = PathBuf::new();
    // verbose output toggle
    let mut do_verbose_output = false;
    for (index, argument) in env::args().enumerate() {
        match argument.as_str() {
            "-h" | "--help" => {
                println!("{HELP_MESSAGE}");
                return ();
            }
            "-v" | "--verbose" => {
                do_verbose_output = true;
            }
            "--version" => {
                println!("Live LaTeX {VERSION_NUMBER}");
                return ();
            }
            "-i" | "--interval" => {
                // set interval to next item
                interval = env::args()
                    .nth(index + 1)
                    .expect("Flag '-i' or '--interval' implied non-existent argument!")
                    .parse()
                    .expect("Failed to parse argument as number!");
            }
            "-d" | "--directory" => {
                // get current directory
                let current_directory = env::current_dir().unwrap();
                // get directory path
                let given_directory_path = env::args()
                    .nth(index + 1)
                    .expect("Flag '-d' or '--directory' implied non-existent argument!");

                // set directory path to the concatenated paths
                directory_path = PathBuf::new()
                    .join(current_directory)
                    .join(given_directory_path);
            }
            _ => (),
        }
    }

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

    if do_verbose_output {
        println!("Server directory: {:#?}", directory_path)
    }

    // INITIAL SETUP
    //
    // attempt to compile for user immediately
    compile_latex(&file_path, &directory_path, do_verbose_output);

    // attempt to open the browser, exit if failed
    match webbrowser::open(URL) {
        Ok(_) if do_verbose_output => println!("Web browser opened at '{URL}'"),
        Err(error) => {
            eprintln!("Failed to open web browser: {error}");
            println!(
                "Go to '{URL}' on your browser manually to see your document"
            );
        }
        _ => (),
    }

    // small usage reminder for user
    println!("Enter 'q' | 'quit' | 'e' | 'exit' to close the program at any point.");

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
                    .execute(move || handle_connection(stream, &in_path, &out_path, interval, do_verbose_output));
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
