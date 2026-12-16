//! Putting a toolpath's settings in the other unit.

use super::*;

impl Op {
    /// Puts its settings in the other unit: `k` is what lengths are multiplied by, `metric`
    /// whether the new unit is the millimetre. Every field is named here, so that a new one
    /// can't be added without saying whether it is a length.
    pub fn change_units(&mut self, k: f64, metric: bool) {
        let Op {
            // Lengths and places on the job.
            passes,
            ramp_angle_limit,
            lead_radius,
            overcut,
            chamfer_width,
            start_depth,
            cut_depth,
            allowance,
            last_allowance,
            tab_length,
            tab_thickness,
            thread_pitch,
            thread_depth,
            tab_spots,
            ramp_distance,
            lead_distance,
            flat_depth,
            paths,
            last_thickness,
            raster_allowance,
            stepover,
            retract_gap,
            boundary_offset,
            tex_cut,
            tex_length,
            gap,
            // Tools keep their own unit: each is turned into the job's.
            tool,
            clearance_tool,
            more_clearance,
            // Hold lengths among other things.
            selector,
            photo,
            // Sums as they were typed: their text stays.
            formulas: _,
            // Angles in degrees, shares, seconds.
            ramp_angle: _,
            lead_angle: _,
            lead_sweep: _,
            raster_angle: _,
            flute_ramp: _,
            tex_variation: _,
            dwell: _,
            // Counts, choices, names.
            tab_count: _,
            thread_passes: _,
            ramp_kind: _,
            ramp_on_lead: _,
            ramp_by_angle: _,
            lead_circular: _,
            lead_out: _,
            order_choices: _,
            start_at: _,
            sharp_corners: _,
            flute_ends: _,
            kind: _,
            name: _,
            side: _,
            climb: _,
            last_pass: _,
            last_reverse: _,
            tabs: _,
            fewer_lifts: _,
            even_rings: _,
            thread_inside: _,
            thread_left: _,
            chamfer_direction: _,
            depth_first: _,
            tabs_off_corners: _,
            tabs_by_hand: _,
            ramp: _,
            lead: _,
            lead_by_angle: _,
            order: _,
            start_mid_span: _,
            project: _,
            raster: _,
            peck: _,
            raster_along_x: _,
            rest_only: _,
            adaptive: _,
            profile_pass: _,
            keep_exact: _,
            zigzag_open: _,
            open_either_way: _,
            moulding_auto: _,
            raster_second: _,
            clear_flat: _,
            retract_to_start: _,
            fill: _,
            hatch: _,
            cross_hatch: _,
            boundary: _,
            z_level: _,
            source: _,
            merged: _,
            notes: _,
            imported: _,
        } = self;
        for length in [
            ramp_angle_limit,
            lead_radius,
            overcut,
            chamfer_width,
            start_depth,
            cut_depth,
            allowance,
            last_allowance,
            tab_length,
            tab_thickness,
            thread_pitch,
            thread_depth,
            ramp_distance,
            lead_distance,
            flat_depth,
            last_thickness,
            raster_allowance,
            stepover,
            retract_gap,
            boundary_offset,
            gap,
        ]
        .into_iter()
        .chain(passes.iter_mut())
        .chain(tex_cut.iter_mut())
        .chain(tex_length.iter_mut())
        .chain(paths.iter_mut().flat_map(|p| p.pts.iter_mut()).flatten())
        .chain(tab_spots.iter_mut().flatten())
        {
            *length *= k;
        }
        *tool = tool.in_units(metric);
        *clearance_tool = clearance_tool.as_ref().map(|t| t.in_units(metric));
        *more_clearance = more_clearance.iter().map(|t| t.in_units(metric)).collect();
        if let Some(f) = selector {
            f.change_units(k);
        }
        if let Some(p) = photo {
            photo_change_units(p, k);
        }
    }
}

/// Puts the lengths of a picture to carve in the other unit, as `Op::change_units` does.
fn photo_change_units(p: &mut crate::photo::PhotoSource, k: f64) {
    let crate::photo::PhotoSource {
        at,
        size,
        file: _,
        angle: _,
        light_deep: _,
        contrast: _,
        from_model: _,
        sketch: _,
        detail: _,
        hatching: _,
    } = p;
    *at = [at[0] * k, at[1] * k];
    *size = [size[0] * k, size[1] * k];
}
