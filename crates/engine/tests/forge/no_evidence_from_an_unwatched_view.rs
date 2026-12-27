use engine::receipt::Evidence;
use engine::view::View;

// Evidence takes a window that was read from the app, and nobody else can make one.
fn main() {
    let seen = engine::watch::Seen::of(View::default());
    let _ = Evidence::text(&seen, Default::default(), "Saved", false);
}
