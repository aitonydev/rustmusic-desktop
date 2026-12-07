#[derive(Debug, Clone, PartialEq)]
pub enum ArtistsMsg {
    Sort(String),
    NoPortrait,
    ClearFilters,
    /// « artists » ou « composers ».
    Mode(&'static str),
    Letter(String),
    /// Défilement de la grille : décalage et décalage maximal (fenêtre qui glisse).
    Scrolled(crate::models::shared::CarouselGeometry),
    SearchSettled(u64),
}
