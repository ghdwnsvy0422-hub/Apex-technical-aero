use apex::canvas::{Area, Canvas};
use apex::flow::Flow;
use apex::menu::{Item, Menu, Page, Press, Settings};
use apex::pages::{slots, View};
use apex::profile::Profile;
use apex::teams::Season;
use glam::Vec2;

const SIZE: Vec2 = Vec2::new(1920.0, 1080.0);
const FRAME: f32 = 1.0 / 60.0;

fn menu(page: Page) -> Menu {
    let mut menu = Menu::new(Settings::default());
    menu.open(page);
    menu
}

fn run(flow: &mut Flow, menu: &Menu, seconds: f32) {
    for _ in 0..(seconds / FRAME).round() as usize {
        flow.advance(menu, SIZE, FRAME);
    }
}

fn focused(menu: &Menu) -> Area {
    slots(SIZE, menu).into_iter().find(|slot| Some(slot.item) == menu.item()).unwrap().area
}

#[test]
fn a_new_page_slides_in_and_comes_to_rest() {
    let menu = menu(Page::Main);
    let mut flow = Flow::default();
    flow.advance(&menu, SIZE, FRAME);
    let (aside, seen) = flow.enter(0);
    assert!(aside.abs() > 0.1 && seen < 0.5, "{aside} {seen}");
    assert!(flow.enter(6).1 <= seen, "later rows start later");
    run(&mut flow, &menu, 0.8);
    for k in 0..12 {
        assert_eq!(flow.enter(k), (0.0, 1.0));
    }
}

#[test]
fn going_back_slides_the_other_way() {
    let mut menu = menu(Page::Settings);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    menu.press(Press::Back);
    flow.advance(&menu, SIZE, FRAME);
    let back = flow.enter(0).0;
    menu.open(Page::Shop);
    flow.advance(&menu, SIZE, FRAME);
    assert!(back * flow.enter(0).0 < 0.0, "{back} {}", flow.enter(0).0);
}

#[test]
fn the_focus_bar_glides_to_the_next_row() {
    let mut menu = menu(Page::Main);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    let from = focused(&menu);
    assert!((flow.focus(from).y - from.y).abs() < 0.01);
    menu.press(Press::Down);
    let to = focused(&menu);
    run(&mut flow, &menu, 0.05);
    let between = flow.focus(to).y;
    assert!(between > from.y + 1.0 && between < to.y - 1.0, "{from:?} {between} {to:?}");
    run(&mut flow, &menu, 0.5);
    assert!((flow.focus(to).y - to.y).abs() < 0.5);
}

#[test]
fn a_wrap_around_never_throws_the_bar_off_the_list() {
    let mut menu = menu(Page::Main);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 1.0);
    let top = focused(&menu);
    menu.press(Press::Up);
    let bottom = focused(&menu);
    for _ in 0..60 {
        flow.advance(&menu, SIZE, FRAME);
        let y = flow.focus(bottom).y;
        assert!(y >= top.y - 0.5 && y <= bottom.y + 0.5, "{y}");
    }
}

#[test]
fn values_glide_and_numbers_count_up() {
    let menu = menu(Page::Sound);
    let mut flow = Flow::default();
    flow.advance(&menu, SIZE, FRAME);
    let first = flow.glide(Item::Volume, 80.0);
    assert!(first < 40.0, "{first}");
    for _ in 0..90 {
        flow.advance(&menu, SIZE, FRAME);
        flow.glide(Item::Volume, 80.0);
    }
    assert!((flow.glide(Item::Volume, 80.0) - 80.0).abs() < 0.5);
}

#[test]
fn a_settled_or_still_flow_has_no_motion() {
    let mut settings = Settings::default();
    settings.shake = false;
    let mut still = Menu::new(settings);
    still.open(Page::Settings);
    let mut flow = Flow::default();
    flow.advance(&still, SIZE, FRAME);
    let area = focused(&still);
    for flow in [flow, Flow::settled()] {
        assert_eq!(flow.enter(9), (0.0, 1.0));
        assert_eq!(flow.focus(area), area);
        assert_eq!(flow.glide(Item::Volume, 55.0), 55.0);
        assert_eq!(flow.traced(), 1.0);
    }
}

#[test]
fn the_circuit_is_drawn_again_when_another_is_chosen() {
    let mut menu = menu(Page::Race);
    let mut flow = Flow::default();
    run(&mut flow, &menu, 3.0);
    assert_eq!(flow.traced(), 1.0);
    menu.press(Press::Right);
    flow.advance(&menu, SIZE, FRAME);
    assert!(flow.traced() < 0.2, "{}", flow.traced());
}

#[test]
fn every_frame_of_a_page_change_draws_inside_reach() {
    let season = Season::load().unwrap();
    let profile = Profile::default();
    let mut canvas = Canvas::new().unwrap();
    let mut flow = Flow::default();
    for page in [Page::Main, Page::Race, Page::Shop, Page::Records, Page::Credits] {
        let menu = menu(page);
        for _ in 0..40 {
            flow.advance(&menu, SIZE, FRAME);
            canvas.begin();
            View { size: SIZE, pad: false, standing: None, season: &season, profile: &profile, summary: None, flow: &flow }.draw(&mut canvas, &menu);
            for vertex in &canvas.vertices {
                assert!(vertex.pos.iter().all(|p| p.is_finite() && p.abs() < 6000.0));
                assert!((0.0..=1.0).contains(&vertex.colour[3]), "{:?}", vertex.colour);
            }
        }
    }
}
