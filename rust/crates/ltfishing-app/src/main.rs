mod boot;

fn main() {
    if boot::run_boot_check() == boot::BootDecision::Exit {
        return;
    }
    boot::open_url("about:blank");
}
