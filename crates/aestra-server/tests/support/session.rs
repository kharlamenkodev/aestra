use aestra_server::{Exchange, HttpFailure};
use serde_json::Value;

pub(crate) struct HttpSession {
    port: u16,
    agent: ureq::Agent,
}

impl HttpSession {
    pub(crate) fn new(port: u16, agent: ureq::Agent) -> Self {
        Self { port, agent }
    }
}

impl Exchange for HttpSession {
    fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), HttpFailure> {
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut response = match method {
            "GET" => self.agent.get(url).call().map_err(HttpFailure::Transport)?,
            "POST" => self
                .agent
                .post(url)
                .send_json(body.ok_or(HttpFailure::MissingBody)?)
                .map_err(HttpFailure::Transport)?,
            _ => return Err(HttpFailure::UnsupportedMethod),
        };
        Ok((
            response.status().as_u16(),
            response
                .body_mut()
                .read_json()
                .map_err(HttpFailure::Transport)?,
        ))
    }
}
