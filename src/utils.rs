// imports
use std::{
    fs::File,
    io,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
};

// the contents of our failure-to-compile display document
const FAILURE_BYTES: &'static [u8] = include_bytes!("failure.pdf");

// sends an HTTP response given a TCP stream, headers, and optional content
macro_rules! send_http {
    // no content case
    {$stream:ident, $do_verbose_output:expr, $($header:literal),+} => {
        // create string for headers
        let mut headers: String = "".to_string();

        // append each header to header string
        $(
            headers = format!("{headers}{}\r\n", $header);
        )+
        // don't forget the empty line
        headers.push_str("\r\n");

        // send to the client
        $stream.write_all(headers.as_bytes()).unwrap();

        if $do_verbose_output {
            println!("\nPacket sent:\n================\n{headers}================");
        }
    };

    // content case
    {$stream:ident, $do_verbose_output:expr, $($header:literal),+, $content:ident} => {
        // create string for headers
        let mut headers: String = "".to_string();

        // append each header to header string
        $(
            headers = format!("{headers}{}\r\n", $header);
        )+

        // get the content length for the header
        let content_length: usize = $content.len();
        // add content length header and empty line
        headers = format!("{headers}Content-Length: {content_length}\r\n\r\n");

        // add headers and content
        let packet: Vec<u8> = {
            let mut temp = headers.as_bytes().to_vec();
            temp.extend($content);
            temp
        };
        $stream.write_all(&packet).unwrap();

        if $do_verbose_output {
            println!("\nPacket sent:\n================\n{headers}[content]\n================");
        }
    };
}

// waits for user input, sends signal to quit
pub fn handle_input(transmitter: mpsc::Sender<bool>) {
    loop {
        let lines = io::stdin().lines();
        // for each line
        for line in lines {
            if let Ok(text) = line {
                // if line is an quit request
                match text.to_lowercase().as_str() {
                    "q" | "quit" | "e" | "exit" => {
                        // send signal to quit
                        transmitter.send(true).unwrap();
                    }
                    _ => (),
                }
            }
        }
    }
}

// attempts to compile a LaTeX file
pub fn compile_latex(file_path: &Path, directory_path: &Path, do_verbose_output: bool) {
    let directory_str = directory_path.to_str().unwrap();
    let file_str = file_path.to_str().unwrap();
    // use pdflatex to compile
    match Command::new("pdflatex")
        .arg("-jobname=document") // sets name of ouput files to 'document'
        .arg(format!("-output-directory={directory_str}")) // sets the output directory
        .arg("-halt-on-error") // don't spawn recovery dialogue
        .arg(file_str) // provide file to compile
        .stdout(Stdio::null()) // silence output
        .stderr(Stdio::null()) // silence errors
        .status()
    {
        // if successful, there's nothing else to do!
        Ok(status) if status.success() => {
            if do_verbose_output {
                println!("\nCompilataion\n================\n{status}\n")
            }
        }
        // if unsuccessful, swap output file with the failure file
        Ok(status) => {
            let mut file = File::create(directory_path.join("document.pdf")).unwrap();
            file.write_all(FAILURE_BYTES).unwrap();
            if do_verbose_output {
                println!("\nCompilataion\n================\n{status}\n")
            }
        }
        // if we failed to even run pdflatex, do the same and warn user
        Err(error) => {
            let mut file = File::create(directory_path.join("document.pdf")).unwrap();
            file.write_all(FAILURE_BYTES).unwrap();
            eprintln!("Failed to call 'pdflatex': {error}");
        }
    }
}
