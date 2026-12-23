use std::{
    io,
    fs::File,
    io::Write,
    process::{Command, Stdio},
    sync::mpsc
};

const FAILURE_BYTES: &'static [u8] = include_bytes!("failure.pdf");

macro_rules! send_http {
    // no content case
    {$stream:ident, $($header:literal),+} => {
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
    };

    // content case
    {$stream:ident, $($header:literal),+, $content:ident} => {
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
    };
}

pub fn handle_input(tx: mpsc::Sender<bool>) {
    loop {
        let lines = io::stdin().lines();
        for line in lines {
            if let Ok(text) = line {
                match text.to_lowercase().as_str() {
                    "q" | "quit" | "e" | "exit" => {
                        tx.send(true).unwrap();
                    },
                    _ => (),
                }
            }
        }
    }
}

pub fn compile_latex(file_path: &str, directory_path: &str) {
    match Command::new("pdflatex")
        .arg("-jobname=document")
        .arg(format!("-output-directory={directory_path}"))
        .arg("-halt-on-error")
        .arg(file_path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) if status.success() => (),
        Ok(_) => {
            let mut file = File::create(format!("{directory_path}/document.pdf")).unwrap(); // FIXME path will have to be dynamic
            file.write_all(FAILURE_BYTES).unwrap();
        }
        Err(_) => {
            // let mut file = File::create("document.pdf").unwrap(); // FIXME path will have to be dynamic
            let mut file = File::create(format!("{directory_path}/document.pdf")).unwrap(); // FIXME path will have to be dynamic
            file.write_all(FAILURE_BYTES).unwrap();
        }
    }
}
