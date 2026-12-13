"""Render the neon hall loop (video_neon_hall) in Blender Cycles.

    blender -b -P tools/blender_neon_hall.py -- --out renders/neon_hall [--frames 1-240] [--samples 96] [--preview]

A one-point-perspective hall of brushed metal over wet concrete, framed by
nine neon-tube portals (amber and cool white, fixtures mounted in dark
channels). The light is the motion: on every beat a wave runs through the
portals, far to near for two bars, near to far for the next two, harder on
the bar's one. The camera holds (no flight: AGENTS §2), breathing in and out
once over the loop.

The loop is exactly 4 bars at 120 BPM (8 s, 240 frames at 30 fps) and frame
240 == frame 0, so `video_pack.py --xfade 0` packs it seamlessly and the
`@video-lock` scene plays it bar-locked at the live tempo.
"""
import argparse, math, os, sys

import bpy

BPM = 120.0
FPS = 30
BARS = 4
FRAMES = int(round(BARS * 4 * 60.0 / BPM * FPS))  # 240
LENGTH = 40.0
W, H = 6.0, 4.2
N_PORTALS = 9
AMBER = (1.0, 0.3, 0.04)
WHITE = (0.78, 0.88, 1.0)


def args():
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    p = argparse.ArgumentParser()
    p.add_argument('--out', default='renders/neon_hall')
    p.add_argument('--frames', default=f'1-{FRAMES}')
    p.add_argument('--samples', type=int, default=96)
    p.add_argument('--preview', action='store_true', help='half size, few samples')
    p.add_argument('--still', type=int, default=0, help='render one frame to <out>.png')
    return p.parse_args(argv)


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def node_mat(name):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    out = nt.nodes.new('ShaderNodeOutputMaterial')
    return m, nt, out


def concrete():
    """Dark polished concrete, wet in patches: the tubes reflect in it."""
    m, nt, out = node_mat('concrete')
    bsdf = nt.nodes.new('ShaderNodeBsdfPrincipled')
    tc = nt.nodes.new('ShaderNodeTexCoord')
    n1 = nt.nodes.new('ShaderNodeTexNoise')
    n1.inputs['Scale'].default_value = 0.35
    n1.inputs['Detail'].default_value = 6.0
    n2 = nt.nodes.new('ShaderNodeTexNoise')
    n2.inputs['Scale'].default_value = 18.0
    n2.inputs['Detail'].default_value = 10.0
    nt.links.new(tc.outputs['Object'], n1.inputs['Vector'])
    nt.links.new(tc.outputs['Object'], n2.inputs['Vector'])
    # Wet patches: low roughness where the big noise is high.
    wet = nt.nodes.new('ShaderNodeMapRange')
    wet.inputs['From Min'].default_value = 0.42
    wet.inputs['From Max'].default_value = 0.62
    wet.inputs['To Min'].default_value = 0.55
    wet.inputs['To Max'].default_value = 0.08
    nt.links.new(n1.outputs['Fac'], wet.inputs['Value'])
    nt.links.new(wet.outputs['Result'], bsdf.inputs['Roughness'])
    col = nt.nodes.new('ShaderNodeMapRange')
    col.inputs['To Min'].default_value = 0.018
    col.inputs['To Max'].default_value = 0.05
    nt.links.new(n2.outputs['Fac'], col.inputs['Value'])
    nt.links.new(col.outputs['Result'], bsdf.inputs['Base Color'])
    bump = nt.nodes.new('ShaderNodeBump')
    bump.inputs['Strength'].default_value = 0.15
    bump.inputs['Distance'].default_value = 0.01
    nt.links.new(n2.outputs['Fac'], bump.inputs['Height'])
    nt.links.new(bump.outputs['Normal'], bsdf.inputs['Normal'])
    nt.links.new(bsdf.outputs['BSDF'], out.inputs['Surface'])
    return m


def brushed_metal(name, base=0.05, rough=0.32):
    """Dark brushed steel panels with vertical seams."""
    m, nt, out = node_mat(name)
    bsdf = nt.nodes.new('ShaderNodeBsdfPrincipled')
    bsdf.inputs['Metallic'].default_value = 0.9
    bsdf.inputs['Base Color'].default_value = (base, base, base * 1.05, 1)
    tc = nt.nodes.new('ShaderNodeTexCoord')
    mp = nt.nodes.new('ShaderNodeMapping')
    mp.inputs['Scale'].default_value = (60.0, 1.0, 1.5)  # streaks along y (the hall)
    nt.links.new(tc.outputs['Object'], mp.inputs['Vector'])
    nz = nt.nodes.new('ShaderNodeTexNoise')
    nz.inputs['Scale'].default_value = 4.0
    nz.inputs['Detail'].default_value = 12.0
    nt.links.new(mp.outputs['Vector'], nz.inputs['Vector'])
    r = nt.nodes.new('ShaderNodeMapRange')
    r.inputs['To Min'].default_value = rough * 0.6
    r.inputs['To Max'].default_value = rough * 1.4
    nt.links.new(nz.outputs['Fac'], r.inputs['Value'])
    nt.links.new(r.outputs['Result'], bsdf.inputs['Roughness'])
    # Panel seams every 2 m along the hall.
    wave = nt.nodes.new('ShaderNodeTexWave')
    wave.wave_type = 'BANDS'
    wave.bands_direction = 'Y'
    wave.inputs['Scale'].default_value = 0.25
    wave.inputs['Distortion'].default_value = 0.0
    wave.wave_profile = 'SAW'
    nt.links.new(tc.outputs['Object'], wave.inputs['Vector'])
    seam = nt.nodes.new('ShaderNodeMapRange')
    seam.inputs['From Min'].default_value = 0.0
    seam.inputs['From Max'].default_value = 0.03
    nt.links.new(wave.outputs['Fac'], seam.inputs['Value'])
    bump = nt.nodes.new('ShaderNodeBump')
    bump.inputs['Strength'].default_value = 0.4
    bump.inputs['Distance'].default_value = 0.02
    mix = nt.nodes.new('ShaderNodeMath')
    mix.operation = 'MULTIPLY_ADD'
    mix.inputs[1].default_value = 0.05
    nt.links.new(nz.outputs['Fac'], mix.inputs[0])
    nt.links.new(seam.outputs['Result'], mix.inputs[2])
    nt.links.new(mix.outputs['Value'], bump.inputs['Height'])
    nt.links.new(bump.outputs['Normal'], bsdf.inputs['Normal'])
    nt.links.new(bsdf.outputs['BSDF'], out.inputs['Surface'])
    return m


def neon(name, rgb):
    """A glass tube whose gas glows: emission plus a little glossy glass
    skin so it catches the other tubes. Strength is keyframed per frame."""
    m, nt, out = node_mat(name)
    em = nt.nodes.new('ShaderNodeEmission')
    em.inputs['Color'].default_value = (*rgb, 1)
    gl = nt.nodes.new('ShaderNodeBsdfGlossy')
    gl.inputs['Roughness'].default_value = 0.05
    # Seen straight by the camera the gas is drawn at 45%: at full strength
    # it burns out to peach-white under AgX, while the light it throws on
    # the steel and the wet floor keeps its full strength and colour.
    black = nt.nodes.new('ShaderNodeEmission')
    black.inputs['Strength'].default_value = 0.0
    dim = nt.nodes.new('ShaderNodeMixShader')
    dim.inputs['Fac'].default_value = 0.55
    nt.links.new(em.outputs['Emission'], dim.inputs[1])
    nt.links.new(black.outputs['Emission'], dim.inputs[2])
    lp = nt.nodes.new('ShaderNodeLightPath')
    seen = nt.nodes.new('ShaderNodeMixShader')
    nt.links.new(lp.outputs['Is Camera Ray'], seen.inputs['Fac'])
    nt.links.new(em.outputs['Emission'], seen.inputs[1])
    nt.links.new(dim.outputs['Shader'], seen.inputs[2])
    add = nt.nodes.new('ShaderNodeAddShader')
    nt.links.new(seen.outputs['Shader'], add.inputs[0])
    nt.links.new(gl.outputs['BSDF'], add.inputs[1])
    nt.links.new(add.outputs['Shader'], out.inputs['Surface'])
    return m, em.inputs['Strength']


def box(name, size, loc, mat):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=loc)
    o = bpy.context.object
    o.name = name
    o.scale = size
    bpy.ops.object.transform_apply(scale=True)
    o.data.materials.append(mat)
    return o


def tube_path(name, pts, radius, mat, closed=True):
    cu = bpy.data.curves.new(name, 'CURVE')
    cu.dimensions = '3D'
    cu.bevel_depth = radius
    cu.bevel_resolution = 4
    sp = cu.splines.new('POLY')
    sp.points.add(len(pts) - 1)
    for p, q in zip(sp.points, pts):
        p.co = (*q, 1.0)
    sp.use_cyclic_u = closed
    o = bpy.data.objects.new(name, cu)
    bpy.context.collection.objects.link(o)
    o.data.materials.append(mat)
    return o


def rounded_rect(hw, z0, z1, y, r=0.18, seg=5):
    """Points of a rectangle (x = ±hw, z0..z1) with rounded corners, at y."""
    pts = []
    corners = [(hw - r, z1 - r, 0.0), (-hw + r, z1 - r, 90.0), (-hw + r, z0 + r, 180.0), (hw - r, z0 + r, 270.0)]
    for cx, cz, a0 in corners:
        for k in range(seg + 1):
            a = math.radians(a0 + 90.0 * k / seg)
            pts.append((cx + r * math.cos(a), y, cz + r * math.sin(a)))
    return pts


def wave_level(frame, i):
    """Brightness of portal i (0 = nearest) at a frame: a base glow plus the
    beat's travelling wave (far to near in bars 1-2, near to far in 3-4)."""
    t = (frame - 1) / FPS * BPM / 60.0  # beats, 0..16
    beat = math.floor(t)
    ph = t - beat
    bar = int(beat // 4)
    order = (N_PORTALS - 1 - i) if bar < 2 else i
    arrive = order / (N_PORTALS - 1) * 0.55  # the wave crosses the hall in ~half a beat
    d = ph - arrive
    accent = 1.0 if beat % 4 == 0 else 0.6
    if d < 0:
        pulse = math.exp(-(d / 0.035) ** 2)  # soft attack as it arrives
    else:
        pulse = math.exp(-d / 0.16)  # gas afterglow
    # The previous beat's wave still fading (wraps cleanly: beat 15 -> beat 0).
    d_prev = ph + 1.0 - arrive
    prev = math.exp(-d_prev / 0.16) * 0.6
    return 0.07 + 1.3 * accent * pulse + prev


def build(samples, preview):
    clear()
    sc = bpy.context.scene
    sc.render.engine = 'CYCLES'
    prefs = bpy.context.preferences.addons['cycles'].preferences
    for kind in ('OPTIX', 'CUDA', 'HIP', 'METAL'):
        try:
            prefs.compute_device_type = kind
            prefs.get_devices()
            if any(d.type == kind for d in prefs.devices):
                for d in prefs.devices:
                    d.use = d.type == kind
                sc.cycles.device = 'GPU'
                print('cycles device', kind)
                break
        except TypeError:
            continue
    sc.cycles.samples = 24 if preview else samples
    sc.cycles.use_denoising = True
    sc.cycles.sample_clamp_indirect = 4.0
    sc.cycles.max_bounces = 6
    sc.render.use_persistent_data = True
    sc.render.resolution_x = 640 if preview else 1280
    sc.render.resolution_y = 360 if preview else 720
    sc.render.fps = FPS
    sc.frame_start = 1
    sc.frame_end = FRAMES
    sc.view_settings.view_transform = 'AgX'
    sc.view_settings.look = 'AgX - Punchy'
    sc.render.image_settings.file_format = 'PNG'

    world = bpy.data.worlds.new('w')
    sc.world = world
    world.use_nodes = True
    world.node_tree.nodes['Background'].inputs['Strength'].default_value = 0.0

    # The hall: floor, ceiling, walls, the far wall.
    conc = concrete()
    wall = brushed_metal('wall')
    ceil = brushed_metal('ceiling', base=0.03, rough=0.45)
    chan = brushed_metal('channel', base=0.015, rough=0.6)
    box('floor', (W + 1, LENGTH + 4, 0.2), (0, LENGTH / 2, -0.1), conc)
    box('ceiling', (W + 1, LENGTH + 4, 0.2), (0, LENGTH / 2, H + 0.1), ceil)
    box('wall_l', (0.2, LENGTH + 4, H), (-W / 2 - 0.1, LENGTH / 2, H / 2), wall)
    box('wall_r', (0.2, LENGTH + 4, H), (W / 2 + 0.1, LENGTH / 2, H / 2), wall)
    box('back', (W + 1, 0.2, H), (0, LENGTH + 1.5, H / 2), wall)
    # Ribs: a dark structural frame behind every portal.
    for i in range(N_PORTALS):
        y = 4.0 + i * 4.0
        for (sx, sz, lx, lz) in ((0.35, H, -W / 2 + 0.17, H / 2), (0.35, H, W / 2 - 0.17, H / 2), (W, 0.3, 0, H - 0.15)):
            box(f'rib{i}', (sx, 0.5, sz), (lx, y + 0.3, lz), chan)

    # The portals: a neon tube in a dark channel, amber and white in turn.
    strengths = []
    for i in range(N_PORTALS):
        y = 4.0 + i * 4.0
        rgb = AMBER if i % 2 == 0 else WHITE
        mat, sock = neon(f'neon{i}', rgb)
        tube_path(f'tube{i}', rounded_rect(W / 2 - 0.45, 0.25, H - 0.45, y), 0.028, mat)
        tube_path(f'chan{i}', rounded_rect(W / 2 - 0.45, 0.25, H - 0.45, y + 0.06), 0.06, chan)
        strengths.append(sock)
    for f in range(1, FRAMES + 1):
        for i, sock in enumerate(strengths):
            sock.default_value = 26.0 * wave_level(f, i)
            sock.keyframe_insert('default_value', frame=f)
    # Keyed on every frame, so the interpolation between keys never shows.

    # Haze: a thin volume so the tubes' light hangs in the air.
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=(0, LENGTH / 2, H / 2))
    hz = bpy.context.object
    hz.scale = (W - 0.05, LENGTH + 3, H - 0.05)
    hm, hnt, hout = node_mat('haze')
    vol = hnt.nodes.new('ShaderNodeVolumePrincipled')
    vol.inputs['Density'].default_value = 0.012
    vol.inputs['Anisotropy'].default_value = 0.4
    hnt.links.new(vol.outputs['Volume'], hout.inputs['Volume'])
    hz.data.materials.append(hm)
    sc.cycles.volume_step_rate = 4.0

    # Camera: low and centred, a slow breath in and out over the loop.
    cam_d = bpy.data.cameras.new('cam')
    cam_d.lens = 24.0
    cam_d.dof.use_dof = True
    cam_d.dof.focus_distance = 12.0
    cam_d.dof.aperture_fstop = 4.0
    cam = bpy.data.objects.new('cam', cam_d)
    sc.collection.objects.link(cam)
    sc.camera = cam
    cam.rotation_euler = (math.radians(88.5), 0, 0)
    for f in range(1, FRAMES + 1):
        s = math.sin((f - 1) / FRAMES * math.tau)
        cam.location = (0.0, -1.0 + 0.6 * s, 1.45)
        cam.keyframe_insert('location', frame=f)


def main():
    a = args()
    build(a.samples, a.preview)
    sc = bpy.context.scene
    out = os.path.abspath(a.out)
    if a.still:
        sc.frame_set(a.still)
        sc.render.filepath = out + '.png'
        bpy.ops.render.render(write_still=True)
        return
    f0, f1 = (int(x) for x in a.frames.split('-'))
    sc.frame_start, sc.frame_end = f0, f1
    os.makedirs(out, exist_ok=True)
    sc.render.filepath = os.path.join(out, 'f')
    bpy.ops.render.render(animation=True)


main()
