use super::list_window::{CEILING, CONTEXT, SLICE, STEP};
use crate::models::shared::{CarouselGeometry, ListWindow};

/// Fait grandir la fenêtre jusqu'au bout, comme les images successives.
fn settle(w: &mut ListWindow) {
    while w.advance(STEP) {}
}

/// Une zone dont on ne connaît que le décalage : sans vue mesurée, la capacité ne bouge pas.
fn at(offset: f32, max: f32) -> CarouselGeometry {
    CarouselGeometry { offset, max, ..Default::default() }
}

/// Une zone défilante modèle sur une liste de 1 841 éléments (les albums d'une bibliothèque).
/// Chaque élément fait `item` px (la hauteur d'une rangée de cartes divisée par les colonnes),
/// la vue `viewport` px, et l'ancrage du défilement garde l'élément regardé en place quand le
/// haut de la fenêtre bouge, comme `anchoring.rs` de karbon-ui.
struct Zone {
    window: ListWindow,
    item: f32,
    viewport: f32,
    offset: f32,
}

impl Zone {
    const LEN: usize = 1841;

    /// La fenêtre ouverte sur l'élément `index`, au milieu de sa plage.
    fn at(index: usize, item: f32, viewport: f32) -> Self {
        let mut window = ListWindow::default();
        window.jump(index);
        let mut zone = Self { window, item, viewport, offset: 0. };
        zone.offset = zone.max() / 2.;
        zone
    }

    fn start(&self) -> usize {
        self.window.range(Self::LEN).start
    }

    fn extent(&self) -> f32 {
        self.window.range(Self::LEN).len() as f32 * self.item
    }

    fn max(&self) -> f32 {
        (self.extent() - self.viewport).max(0.)
    }

    /// Position, dans toute la liste, du haut de la vue.
    fn position(&self) -> f32 {
        self.start() as f32 * self.item + self.offset
    }

    /// Le haut de la fenêtre a quitté `before` : le décalage suit le contenu.
    fn anchor(&mut self, before: usize) {
        self.offset += (before as f32 - self.start() as f32) * self.item;
        self.offset = self.offset.clamp(0., self.max());
    }

    /// Un cran de molette de `delta` px (négatif : vers le haut), puis les images qui
    /// finissent d'agrandir la fenêtre.
    fn wheel(&mut self, delta: f32) {
        self.offset = (self.offset + delta).clamp(0., self.max());
        let before = self.start();
        let geometry =
            CarouselGeometry { offset: self.offset, max: self.max(), viewport: self.viewport, extent: self.extent() };
        self.window.scrolled(geometry, Self::LEN, false);
        self.anchor(before);
        loop {
            let before = self.start();
            if !self.window.advance(STEP) {
                break;
            }
            self.anchor(before);
        }
    }
}

#[test]
fn a_new_window_shows_the_first_items() {
    let w = ListWindow::new(96);
    assert_eq!(w.range(1000), 0..96);
    assert_eq!(w.range(30), 0..30);
}

#[test]
fn approaching_the_bottom_grows_by_steps_then_drops_a_slice_on_top() {
    let mut w = ListWindow::new(96);
    assert!(w.scrolled(at(1000., 1200.), 1000, false));
    assert_eq!(w.range(1000), 0..96 + STEP);
    assert!(w.growing());
    settle(&mut w);
    assert!(!w.growing());
    assert_eq!(w.range(1000), SLICE..96 + SLICE);
}

#[test]
fn a_window_never_grows_past_the_list() {
    let mut w = ListWindow::new(96);
    assert!(!w.scrolled(at(1000., 1200.), 96, false));
    assert!(w.more(100, true));
    // Au-delà de la capacité, la première tranche part en haut.
    assert_eq!(w.range(100), SLICE..100);
    assert!(!w.more(100, true));
}

#[test]
fn growing_does_not_stack_a_second_slice() {
    let mut w = ListWindow::new(96);
    assert!(w.more(1000, false));
    assert!(!w.more(1000, false));
}

#[test]
fn approaching_the_top_gives_back_the_slice_before() {
    let mut w = ListWindow::new(96);
    w.jump(500);
    assert_eq!(w.range(1000), 500 - CONTEXT..596 - CONTEXT);
    assert!(w.scrolled(at(100., 5000.), 1000, false));
    assert_eq!(w.range(1000).start, 500 - CONTEXT - SLICE);
    assert_eq!(w.range(1000).len(), 96);
}

#[test]
fn a_jump_targets_the_item_inside_a_new_zone() {
    let mut w = ListWindow::new(96);
    let view = w.view;
    w.jump(5);
    assert_eq!(w.range(1000), 0..96);
    assert_eq!(w.target_slot(), Some(5));
    assert_eq!(w.view, view + 1);
    w.reset();
    assert_eq!(w.target_slot(), None);
    assert_eq!(w.range(1000), 0..96);
}

/// Une grille de 9 colonnes (30 px par album) dans une grande fenêtre : la vue et les deux
/// zones d'approche (`NEAR`) ne tiennent pas dans les 96 éléments d'une fenêtre ordinaire, et
/// une tranche rendue en haut met le décalage dans la zone d'approche du bas.
const ITEM: f32 = 30.;
const VIEWPORT: f32 = 1400.;
/// Un cran de molette de souris à crans (une souris sans roue libre).
const NOTCH: f32 = 120.;

#[test]
fn scrolling_up_reaches_the_top_of_a_large_view() {
    let mut zone = Zone::at(900, ITEM, VIEWPORT);
    for notch in 0..2_000 {
        zone.wheel(-NOTCH);
        if zone.start() == 0 && zone.offset == 0. {
            return;
        }
        assert!(notch < 1_999, "bloqué à l'élément {}", zone.position() / ITEM);
    }
}

#[test]
fn scrolling_down_reaches_the_end_of_a_large_view() {
    let mut zone = Zone::at(900, ITEM, VIEWPORT);
    for _ in 0..2_000 {
        zone.wheel(NOTCH);
        if zone.start() + zone.window.range(Zone::LEN).len() == Zone::LEN && zone.offset == zone.max() {
            return;
        }
    }
    panic!("bloqué à l'élément {}", zone.position() / ITEM);
}

#[test]
fn every_notch_moves_the_view_by_one_notch() {
    // Le retour au même point : la fenêtre bascule d'une tranche à l'autre et la vue n'avance
    // plus, dans un sens comme dans l'autre.
    for direction in [-1., 1.] {
        let mut zone = Zone::at(900, ITEM, VIEWPORT);
        let before = zone.position();
        for _ in 0..50 {
            zone.wheel(direction * NOTCH);
        }
        let moved = zone.position() - before;
        assert!((moved - direction * 50. * NOTCH).abs() < 1., "{direction} : {moved} px sur {}", 50. * NOTCH);
    }
}

#[test]
fn the_window_fits_a_large_view_but_stays_bounded() {
    let mut w = ListWindow::default();
    let built = w.range(Zone::LEN).len();
    let geometry = CarouselGeometry { offset: 0., max: 5000., viewport: VIEWPORT, extent: built as f32 * ITEM };
    w.scrolled(geometry, Zone::LEN, false);
    assert!(w.capacity >= SLICE + ((VIEWPORT + 2. * 600.) / ITEM).ceil() as usize);
    assert!(w.capacity <= CEILING);
    // Une vue démesurée ne dépasse pas le plafond.
    let huge = CarouselGeometry { viewport: 1e9, extent: built as f32, ..geometry };
    w.scrolled(huge, Zone::LEN, false);
    assert_eq!(w.capacity, CEILING);
}

#[test]
fn the_capacity_never_shrinks_and_ignores_an_unmeasured_view() {
    let mut w = ListWindow::default();
    let built = w.range(Zone::LEN).len() as f32;
    for geometry in [
        at(0., 5000.),
        CarouselGeometry { viewport: f32::NAN, extent: built * ITEM, ..at(0., 5000.) },
        CarouselGeometry { viewport: VIEWPORT, extent: 0., ..at(0., 5000.) },
    ] {
        w.scrolled(geometry, Zone::LEN, false);
        assert_eq!(w.capacity, 96, "{geometry:?}");
    }
    let small = CarouselGeometry { viewport: 300., extent: built * 200., ..at(0., 5000.) };
    w.scrolled(small, Zone::LEN, false);
    assert_eq!(w.capacity, 96);
}

/// Onze cartes de 150 px séparées de 18 px dans une vue de 950 px.
fn eleven_cards(offset: f32) -> crate::models::shared::CarouselGeometry {
    let extent = 11. * 150. + 10. * 18.;
    crate::models::shared::CarouselGeometry { offset, max: extent - 950., viewport: 950., extent }
}

#[test]
fn an_arrow_slides_by_whole_cards() {
    use super::carousel::slide_target;
    // 950 px tiennent 5 cartes entières (5 × 168 = 840).
    assert_eq!(slide_target(eleven_cards(0.), 0., true, 11), 840.);
    assert_eq!(slide_target(eleven_cards(840.), 840., false, 11), 0.);
}

#[test]
fn an_arrow_stops_at_the_ends() {
    use super::carousel::slide_target;
    let g = eleven_cards(840.);
    assert_eq!(slide_target(g, 840., true, 11), g.max);
    assert_eq!(slide_target(eleven_cards(100.), 100., false, 11), 0.);
}

#[test]
fn an_arrow_snaps_a_free_scroll_to_a_card() {
    use super::carousel::slide_target;
    // Vingt cartes, défilées à la main à 180 px : repart du bord de la 2e carte (168).
    let extent = 20. * 150. + 19. * 18.;
    let g = crate::models::shared::CarouselGeometry { offset: 180., max: extent - 950., viewport: 950., extent };
    assert_eq!(slide_target(g, 180., true, 20), 168. + 840.);
}

#[test]
fn a_glide_sets_the_arrows_once_and_never_rebuilds_on_the_way() {
    let mut s = crate::models::shared::CarouselScroll::default();
    assert!(s.scrolled(eleven_cards(0.)));
    assert!(!s.can_go_back() && s.can_go_forward());
    // La flèche : l'état d'arrivée tout de suite (la vue est rebâtie par le clic).
    s.glide(1, 840.);
    assert!(s.can_go_back());
    // Chaque image du glissement : rien à rebâtir, arrivée comprise.
    for offset in [12., 200., 600., 820., 840.] {
        assert!(!s.scrolled(eleven_cards(offset)), "{offset}");
    }
    assert!(!s.gliding);
}

#[test]
fn the_wheel_during_a_glide_hands_the_arrows_back_to_the_position() {
    let mut s = crate::models::shared::CarouselScroll::default();
    s.scrolled(eleven_cards(400.));
    s.glide(1, 0.);
    s.scrolled(eleven_cards(300.));
    // Molette vers la droite pendant le retour au début.
    s.scrolled(eleven_cards(350.));
    assert!(!s.gliding);
    assert!(s.can_go_back());
}
