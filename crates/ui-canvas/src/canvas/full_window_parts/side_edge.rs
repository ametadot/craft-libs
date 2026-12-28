//! `FullWindowSideEdge`: the edge a side column of a full-window dialog is dragged wider or narrower by.

use crate::contract::{
    Access, Bind, BindMut, Common, Component, Cx, Edit as _, EditResponse, MeasureCx, Pad, PaintUi, PartsCx, Pointer as _, Props as _, Role,
    Show as _, pad_of,
};
use crate::docking::divider::{self, Divider, Drag};
use crate::docking::{DockSizes, Splitter};
use crate::runtime::env::{Env, Label};
use crate::runtime::focus::KeyUse;
use crate::style::{ComponentStyle, StyleCx};
use craft_behavior::{Axis, Metrics, PartKey};
use egui::{Rect, Ui, Vec2};

pub(super) const EDGE: PartKey = PartKey::new("edge");

/// The least width a drag gives the column, in points. The column itself stays as wide as its content needs.
const LEAST: f32 = 240.0;

/// The most of the dialog's width a drag gives the column: the share an end region takes at most.
const MOST: f32 = 0.5;

/// The style of the edge: how far around it the pointer grabs it, and its key steps.
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub struct FullWindowSideEdgeStyle {
    #[style(metrics)]
    metrics: Metrics,
    sizes: DockSizes,
    /// From the edge to the dialog's end beside the column's width: the padding of the side region before the column, and
    /// the column's own on both sides.
    beside: f32,
}

/// The inner edge of the one side column of a full-window dialog, which resizes the column. It is shown just before the
/// column with [`show_on_rule`](Self::show_on_rule), and [`FullWindowSide::width_at_least`](super::FullWindowSide::width_at_least)
/// takes its value: the width the column is dragged to in points, 0 for the width of its content.
///
/// - **Look.** Nothing at rest, as the rule beside the canvas already draws the edge; the accent line under the pointer
///   and while dragged.
/// - **Pointer.** A drag sets the width, as one edit gesture; a double click goes back to the width of the content.
/// - **Keyboard and AccessKit.** A splitter named by the label and a Tab stop: the arrow keys move it by a step, Shift
///   by a jump.
#[derive(crate::contract::Component, crate::contract::Props)]
pub struct FullWindowSideEdge<'a> {
    #[common]
    common: Common,
    width: Bind<'a, f32>,
    /// The dialog's rect: the column ends at its reading end.
    dialog: Rect,
}

impl<'a> FullWindowSideEdge<'a> {
    /// The edge named `label` of a column `width` wide in a dialog that fills `dialog`.
    pub fn new(label: impl Into<Label>, width: Bind<'a, f32>, dialog: Rect) -> Self {
        FullWindowSideEdge { common: Common::new(), width, dialog }.label(label)
    }

    /// Shows the edge on the rule between the canvas and the side region whose next place `ui` stands at. It takes no room
    /// of the region.
    pub fn show_on_rule(self, ui: &mut Ui) -> EditResponse<f32> {
        let env = Env::of(ui);
        let (pad, reach) = (pad_of(&env.tokens, Pad::Regular), DockSizes::of_scope(ui).reach);
        let room = ui.available_rect_before_wrap();
        let at = if env.direction.is_rtl() { room.right() + pad } else { room.left() - pad };
        self.show_at(ui, Rect::from_x_y_ranges(at - reach / 2.0..=at + reach / 2.0, room.y_range()))
    }

    /// The width a saved `width` gives in a dialog that fills `dialog`: at most the share a drag gives, and 0, the width
    /// of the content, for a width that is not a number.
    pub fn held(width: f32, dialog: Rect) -> f32 {
        if width.is_finite() { width.clamp(0.0, Self::most(dialog)) } else { 0.0 }
    }

    /// The most a drag gives the column in `dialog`.
    fn most(dialog: Rect) -> f32 {
        (dialog.width() * MOST).max(LEAST)
    }

    /// The edge as a divider in reading order across `rect`, and the coordinate its width counts from.
    fn divider(&self, rect: Rect, rtl: bool, style: &FullWindowSideEdgeStyle) -> (Divider, f32) {
        let at = rect.center().x;
        let end = if rtl { at + (at - self.dialog.left()) } else { self.dialog.right() } - style.beside;
        let most = Self::most(self.dialog);
        (Divider::new(Axis::X, at, rect, (end - most, end - LEAST), style.sizes.reach), end)
    }
}

impl Component for FullWindowSideEdge<'_> {
    const ROLE: Role = Role::GROUP;
    const KEYS: KeyUse = KeyUse::SPLITTER;
    type Style = FullWindowSideEdgeStyle;
    type Output = EditResponse<f32>;

    fn style(cx: &StyleCx<'_>, _: FullWindowSideEdgeStyleKey) -> FullWindowSideEdgeStyle {
        let sizes = DockSizes::style(cx);
        let beside = 3.0 * pad_of(cx.tokens, Pad::Regular);
        FullWindowSideEdgeStyle { metrics: Metrics::new(), sizes, beside }
    }

    fn fills(&self) -> Option<Axis> {
        Some(Axis::Y)
    }

    fn measure(&mut self, cx: &MeasureCx<'_, Self>) -> Vec2 {
        Vec2::new(cx.style.sizes.reach, 0.0)
    }

    fn bind(&mut self) -> Option<BindMut<'_, f32>> {
        Some(self.width.reborrow())
    }

    fn parts(&mut self, rect: Rect, cx: &mut PartsCx<'_, Self>) {
        let (divider, _) = self.divider(rect, cx.flow.is_rtl(), cx.style);
        divider::declare(cx, rect, EDGE, 0, &divider);
    }

    fn update(&mut self, cx: &mut Cx<'_, Self>) {
        let (divider, end) = self.divider(cx.rect, cx.flow.is_rtl(), cx.style);
        let width = |at: f32| end - at.clamp(divider.lo, divider.hi);
        if cx.part(EDGE.at(0)).press.double_pressed() {
            cx.set(0.0);
            return;
        }
        let dragged = divider::pointer(cx, EDGE, 0, &divider);
        if let Some(Drag::Start(_)) = dragged {
            cx.begin();
        }
        match dragged {
            Some(Drag::Start(at) | Drag::To(at)) => cx.propose(width(at)),
            Some(Drag::Release) => {
                if cx.gesture().is_some()
                    && let Some(at) = divider::pointer_coord(cx, EDGE, 0, &divider)
                {
                    cx.propose(width(at));
                }
                cx.commit();
            }
            None => {}
        }
        let sizes = cx.style.sizes;
        if let Some((_, at)) = divider::keys(cx, EDGE, &[(0, divider)], sizes.step, sizes.jump) {
            cx.set(width(at));
        }
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        ui.face(EDGE.at(0), Splitter::new(Axis::X).boundary(cx.rect.center().x));
    }

    fn access(&self, access: &mut Access, cx: &Cx<'_, Self>) {
        let (divider, _) = self.divider(cx.rect, cx.flow.is_rtl(), cx.style);
        divider::describe(access, EDGE, 0, &divider, cx.resolved.label, cx.style.sizes.step);
    }

    fn finish(self, cx: Cx<'_, Self>) -> EditResponse<f32> {
        cx.edit_response()
    }
}
