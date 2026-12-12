//! A picture made a little at a time between frames, where there are no threads.

use super::image_key::ImageKey;
use super::order::Order;
use super::types::{Finished, Pass, Stage};
use crate::model3d::render3d::Baked;
use crate::model3d::render3d::Raster;
use crate::model3d::render3d::WoodTable;
use crate::platform::Instant;
use egui::Color32;
use std::sync::mpsc::Sender;
use std::sync::Arc;

/// A picture made a few rows at a time, for a browser: there, nothing runs beside the page, so a
/// whole sharp picture at once would freeze it for seconds after every move.
pub(super) struct Steps {
    order: Order,
    baked: Arc<Baked>,
    wood: Option<Arc<WoodTable>>,
    /// The stages still to make, first first.
    stages: Vec<Stage>,
    pass: Option<Pass>,
    send: Sender<Finished>,
    started: Instant,
}

impl Steps {
    pub(super) fn new(order: Order, send: Sender<Finished>) -> Steps {
        let started = Instant::now();
        let (baked, wood) = order.prepare();
        let mut stages = order.stages();
        stages.reverse();
        Steps { order, baked, wood, stages, pass: None, send, started }
    }

    /// Goes on for about `ms` milliseconds. True once every stage is handed over.
    pub(super) fn step(&mut self, ms: f32) -> bool {
        let began = Instant::now();
        loop {
            if self.pass.is_none() {
                let Some(stage) = self.stages.pop() else { return true };
                let (width, height, samples, refine) = self.order.sizes(&self.baked, stage);
                self.pass = Some(Pass {
                    stage,
                    width,
                    height,
                    samples,
                    refine,
                    out: vec![Color32::TRANSPARENT; width * height],
                    first: None,
                    row: 0,
                });
            }
            // Made just above when there was none.
            let Some(pass) = self.pass.as_mut() else { return true };
            let scene = self.order.scene(&self.baked, self.wood.as_deref(), pass.stage, None);
            let raster = Raster::new(self.order.rect, pass.width, pass.height);
            while pass.row < pass.height {
                let y = pass.row;
                let line = &mut pass.out[y * pass.width..(y + 1) * pass.width];
                match &pass.first {
                    None => scene.base_row(&raster, y, line, pass.samples),
                    Some(first) => scene.refine_row(&raster, first, y, line, pass.refine),
                }
                pass.row += 1;
                if began.elapsed().as_secs_f32() * 1000.0 >= ms {
                    break;
                }
            }
            if pass.row < pass.height {
                return false;
            }
            if pass.first.is_none() && pass.refine > pass.samples {
                pass.first = Some(pass.out.clone());
                pass.row = 0;
                continue;
            }
            // The pass just worked on.
            let Some(pass) = self.pass.take() else { return self.stages.is_empty() };
            // A first picture is handed over as not yet the sharp one, as when made on a thread.
            let fine = self.order.key.fine && pass.stage != Stage::First;
            let _ = self.send.send(Finished {
                key: ImageKey { fine, ..self.order.key.clone() },
                baked_for: self.order.baked_for,
                baked: self.baked.clone(),
                wood_for: self.order.wood_for,
                wood: self.wood.clone(),
                picture: egui::ColorImage::new([pass.width, pass.height], pass.out),
                seconds: self.started.elapsed().as_secs_f32(),
            });
            if began.elapsed().as_secs_f32() * 1000.0 >= ms {
                return self.stages.is_empty();
            }
        }
    }
}
