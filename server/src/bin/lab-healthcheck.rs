//! Distroless container liveness probe using Bundu Standards' HTTP check.
fn main() {
    std::process::exit(bundu_site::ops::healthcheck_exit_code());
}
