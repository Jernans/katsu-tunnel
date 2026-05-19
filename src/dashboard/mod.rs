/// Inline HTML dashboard renderer
pub fn render_dashboard() -> String {
    include_str!("../../static/dashboard.html").to_string()
}
