use std::error::Error;
use std::io;
use std::iter;

use url::Url;

use crate::HttpError;

pub(crate) fn classify(error: reqwest::Error, destination: &Url) -> HttpError {
    let error = error.without_url();
    let host = host_and_port(destination);
    let cause = root_cause(&error);
    if causes(&error).any(|cause| cause.is::<rustls::Error>()) {
        return HttpError::Tls(format!(
            "A secure connection to {host} could not be set up ({cause}). Check the server's certificate, or turn off TLS verification if you trust it."
        ));
    }
    if error.is_connect() {
        return HttpError::NoConnection(format!(
            "Could not connect to {host} ({cause}). Check the address, your network and that the server is running."
        ));
    }
    HttpError::Other(format!("{error}: {cause}"))
}

fn causes<'a>(error: &'a (dyn Error + 'static)) -> impl Iterator<Item = &'a (dyn Error + 'static)> {
    iter::successors(Some(error), |&current| next_cause(current))
}

fn next_cause<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a (dyn Error + 'static)> {
    let wrapped = error
        .downcast_ref::<io::Error>()
        .and_then(io::Error::get_ref)
        .map(|inner| inner as &(dyn Error + 'static));
    wrapped.or_else(|| error.source())
}

fn root_cause(error: &(dyn Error + 'static)) -> String {
    causes(error).last().map(ToString::to_string).unwrap_or_default()
}

pub(crate) fn host_and_port(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port_or_known_default() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}
