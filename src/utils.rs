use std::{process::{Command, Stdio}, fs, fs::OpenOptions, io::Write};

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

fn replace_file(old_file_path: &str, new_content: &'static [u8]) {
    match fs::exists(old_file_path) {
        Ok(true) => (), // all good, nothing to do
        Ok(false) => { // file doesn't exit, make it
            fs::File::create(old_file_path).expect(format!("Failed to create file: {old_file_path}").as_str());
        }
        // something jank happened
        Err(error) => eprintln!("Couldn't check file {old_file_path}: {error}"),
    }

    // grab new file content
    // let content = fs::read(new_file_path).unwrap();
    // overwrite old file content
    let mut file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(old_file_path)
        .unwrap();
    file.write_all(new_content).unwrap();
}

pub fn compile_latex(file_path: &str) {
    match Command::new("pdflatex")
        .arg("-jobname=document")
        .arg("-halt-on-error")
        .arg(file_path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(status) if status.success() => (),
        Ok(_) => {
            replace_file("document.pdf", FAILURE_BYTES);
        }
        Err(_) => {
            replace_file("document.pdf", FAILURE_BYTES);
        }
    }
}
