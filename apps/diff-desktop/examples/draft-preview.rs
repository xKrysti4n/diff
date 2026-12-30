#![windows_subsystem = "windows"]

fn main() -> anyhow::Result<()> {
    diff_desktop::views::draft_preview::run()
}
