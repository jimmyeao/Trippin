//! Both inks share the pressure projection. Velocity is UV/second,
//! pressure differences in cells. Keep the expensive colour grid out
//! of the iterative solve.
use super::private::{Factory, Mode, Passes};
use wgpu::BindingResource::{Sampler, TextureView as T};

pub fn build(b: &Factory<'_>, p: &mut Passes, marble: bool) {
    let field = |size| b.texture("paint field", size, wgpu::TextureUsages::STORAGE_BINDING);
    let small = || field([256, 144, 1]);
    let (va, vb, pa, pb, tmp) = (small(), small(), small(), small(), small());
    let (w, h) = if marble { (1920, 1080) } else { (1280, 720) };
    let large = || field([w, h, 1]);
    let (a, c, s) = (large(), large(), b.linear());
    let grid = [32, 18, 1];
    let full = [w / 8, h / 8, 1];
    let step = |entry, x, y, z| b.step(entry, &[(2, T(x)), (3, T(y)), (5, T(z))], grid);
    // Leave the forced field in B, the projected one in A, then
    // self-advect A back to B for next frame.
    if marble {
        p.steps.push(b.step("vortex", &[b.frame(), (2, T(&vb)), (5, T(&va))], grid));
        p.steps.push(b.step("damp", &[b.frame(), (2, T(&va)), (5, T(&vb))], grid));
    } else {
        p.steps.push(b.step("push", &[b.frame(), (2, T(&vb)), (5, T(&va))], grid));
        p.steps.push(b.step("curl", &[(2, T(&va)), (5, T(&tmp))], grid));
        p.steps.push(b.step("confine", &[b.frame(), (2, T(&va)), (3, T(&tmp)), (5, T(&vb))], grid));
    }
    p.steps.push(b.step("divergence", &[(2, T(&vb)), (5, T(&tmp))], grid));
    let pair = [step("jacobi", &pa, &tmp, &pb), step("jacobi", &pb, &tmp, &pa)];
    for _ in 0..if marble { 10 } else { 12 } {
        p.steps.extend(pair.iter().cloned());
    }
    p.steps.push(step("project", &vb, &pa, &va));
    let advect = if marble { "flow" } else { "flow_fluid" };
    p.steps.push(b.step(advect, &[b.frame(), (1, Sampler(&s)), (2, T(&va)), (5, T(&vb))], grid));
    if marble {
        let (ha, hc) = (large(), large());
        let next = |x, y, u, v| {
            let sim = b.step(
                "marble",
                &[b.frame(), (1, Sampler(&s)), (2, T(x)), (3, T(y)), (4, T(&vb)), (5, T(u)), (6, T(v))],
                full,
            );
            let view = b.layer(
                "vs_full",
                "fs_marble",
                Mode::Solid,
                &[b.frame(), (1, Sampler(&s)), (2, T(u)), (3, T(v))],
                3,
                1,
            );
            (sim, view)
        };
        let (sim, view) = next(&a, &ha, &c, &hc);
        p.steps.push(sim);
        p.layers.push(view);
        p.alternate = Some(next(&c, &hc, &a, &ha));
    } else {
        p.steps.push(b.step("deposit", &[b.frame(), (2, T(&a)), (5, T(&c))], full));
        // Backtrace through the projected current used for this step,
        // before self-advection shifts the jet downstream for the next.
        p.steps.push(b.step("dye", &[b.frame(), (1, Sampler(&s)), (2, T(&c)), (4, T(&va)), (5, T(&a))], full));
        p.layers.push(b.layer("vs_full", "fs_fluid", Mode::Solid, &[b.frame(), (1, Sampler(&s)), (2, T(&a))], 3, 1));
    }
}
