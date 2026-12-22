use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let config = match litterkeep_webmail::config::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("litterkeep-webmail: configuration error: {error:?}");
            return ExitCode::FAILURE;
        }
    };
    let listener = match tokio::net::TcpListener::bind(config.bind).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("litterkeep-webmail: cannot bind {}: {error}", config.bind);
            return ExitCode::FAILURE;
        }
    };
    let state = litterkeep_webmail::api::AppState::new(config);
    if let Err(error) = axum::serve(listener, litterkeep_webmail::api::router(state)).await {
        eprintln!("litterkeep-webmail: server stopped: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
