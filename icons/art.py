# Objets 3D de l'interface, un jeu par couleur de thème (ui/art/*.webp).
#   blender -b --factory-startup -P icons/art.py
import math
import os
import tempfile

import bmesh
import bpy
import numpy as np
from mathutils import Vector

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "ui", "art")
ACCENTS = {"cobalt": "3355E0", "emerald": "12855A", "teal": "0C7C91", "plum": "8440B8", "raspberry": "C0305E"}
ONLY = os.environ.get("ART_ACCENT")


def linear(hex_color):
    def channel(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return tuple(channel(int(hex_color[i:i + 2], 16) / 255) for i in (0, 2, 4)) + (1.0,)


def material(name, color, roughness, coat=0.0, metallic=0.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = linear(color)
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    shader.inputs["Coat Weight"].default_value = coat
    shader.inputs["Coat Roughness"].default_value = 0.12
    return mat


def add(mesh_name, bm, mat, location, rotation, bevel):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(mesh_name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(mesh_name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location = location
    obj.rotation_euler = [math.radians(a) for a in rotation]
    obj.data.materials.append(mat)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    mod = obj.modifiers.new("bevel", "BEVEL")
    mod.width = bevel
    mod.segments = 6
    mod.limit_method = "ANGLE"
    mod.harden_normals = False
    return obj


def prism(points, depth, mat, location=(0, 0, 0), rotation=(0, 0, 0), bevel=0.04):
    """Contour dans le plan XZ (face à la caméra), extrudé en profondeur."""
    bm = bmesh.new()
    face = bm.faces.new([bm.verts.new((x, -depth / 2, z)) for x, z in points])
    extruded = bmesh.ops.extrude_face_region(bm, geom=[face])
    for v in (e for e in extruded["geom"] if isinstance(e, bmesh.types.BMVert)):
        v.co.y = depth / 2
    return add("prism", bm, mat, location, rotation, bevel)


def rounded(width, height, radius):
    points = []
    for cx, cz, start in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for step in range(13):
            a = math.radians(start + step * 90 / 12)
            points.append((cx * (width / 2 - radius) + radius * math.cos(a),
                           cz * (height / 2 - radius) + radius * math.sin(a)))
    return points


def sheet(mat, ink, location, rotation, scale=1.0):
    paper = prism(rounded(1.5 * scale, 1.9 * scale, 0.14), 0.07, mat, location, rotation, 0.025)
    for z, width in ((0.55, 0.9), (0.28, 0.9), (0.01, 0.55)):
        line = prism(rounded(width * scale, 0.11, 0.05), 0.03, ink, bevel=0.012)
        line.parent = paper
        line.location = ((-0.45 + width / 2) * scale, -0.05, z * scale)


# Chaque objet prend t de 0 (au repos) à 1 (survolé).
def files(m, t):
    sheet(m["deep"], m["deep"], (-0.2 - 0.45 * t, 0.3, 0.05 + 0.05 * t), (0, -7 - 12 * t, 0))
    sheet(m["accent"], m["paper"], (0.2 + 0.45 * t, 0.12, 0.0 + 0.1 * t), (0, 8 + 10 * t, 0))
    sheet(m["paper"], m["accent"], (0.0, -0.14, -0.15 + 0.3 * t), (0, 0, 0))


def folder(m, t):
    back = [(-1.35, -1.05), (1.35, -1.05), (1.35, 0.7), (0.12, 0.7), (-0.18, 1.02), (-1.35, 1.02)]
    prism(back, 0.18, m["deep"], (0, 0.36, 0), bevel=0.07)
    sheet(m["paper"], m["line"], (-0.16 - 0.14 * t, 0.16, -0.02 + 0.45 * t), (0, -4 - 6 * t, 0), 0.92)
    sheet(m["paper"], m["accent"], (0.22 + 0.16 * t, -0.02, -0.1 + 0.62 * t), (0, 4 + 7 * t, 0), 0.92)
    # Le rabat pivote sur son bord bas.
    front = [(x, z + 0.775) for x, z in rounded(2.76, 1.55, 0.2)]
    prism(front, 0.2, m["accent"], (0, -0.28, -1.08), (8 + 24 * t, 0, 0), 0.085)


def bubble(width, height, side):
    tail = [(side * width * 0.3, -height / 2 + 0.05), (side * width * 0.36, -height / 2 - 0.42),
            (side * width * 0.04, -height / 2 + 0.05)]
    return tail


def text(m, t):
    at = (0.42 + 0.14 * t, 0.42, 0.46 + 0.2 * t)
    prism(rounded(1.9, 1.3, 0.34), 0.24, m["paper"], at, (0, 5 * t, 0), 0.085)
    prism(bubble(1.9, 1.3, 1), 0.2, m["paper"], at, (0, 5 * t, 0), 0.05)
    front = (-0.3 - 0.08 * t, -0.2, -0.2 - 0.06 * t)
    prism(rounded(2.35, 1.55, 0.4), 0.3, m["accent"], front, (0, -4 * t, 0), 0.11)
    prism(bubble(2.35, 1.55, -1), 0.24, m["accent"], front, (0, -4 * t, 0), 0.06)
    for i, x in enumerate((-0.56, 0.0, 0.56)):
        # Les trois points se soulèvent l'un après l'autre.
        lift = 0.2 * math.sin(math.pi * min(1.0, max(0.0, t * 1.6 - i * 0.3)))
        prism(rounded(0.34, 0.34, 0.169), 0.12, m["paper"], (front[0] + x, -0.4, front[2] + lift), bevel=0.05)


ARROW = [(-0.27, 0.72), (0.27, 0.72), (0.27, 0.0), (0.66, 0.0), (0.0, -0.74), (-0.66, 0.0), (-0.27, 0.0)]


def receive(m, t):
    prism(rounded(2.9, 0.34, 0.14), 1.5, m["paper"], (0, 0.25, -1.02), bevel=0.11)
    for x in (-1.29, 1.29):
        prism(rounded(0.32, 0.9, 0.14), 1.5, m["paper"], (x, 0.25, -0.62), bevel=0.11)
    prism(rounded(2.9, 0.62, 0.16), 0.26, m["paper"], (0, -0.52, -0.86), bevel=0.11)
    prism(rounded(2.9, 0.9, 0.16), 0.26, m["paper"], (0, 0.98, -0.62), bevel=0.11)
    prism(ARROW, 0.46, m["accent"], (0, 0.1, 0.62 - 0.55 * t), (0, 0, 0), 0.14)


def pc(m, t):
    prism(rounded(2.9, 1.95, 0.22), 0.24, m["paper"], (0, 0, 0.28), bevel=0.085)
    prism(rounded(2.56, 1.6, 0.1), 0.05, m["accent"], (0, -0.13, 0.28), bevel=0.018)
    prism([(-0.3, -0.5), (0.3, -0.5), (0.22, 0.2), (-0.22, 0.2)], 0.16, m["deep"], (0, 0.08, -0.78), bevel=0.05)
    prism(rounded(1.4, 0.16, 0.078), 0.8, m["paper"], (0, 0, -1.28), bevel=0.06)


def area(scene, location, power, size):
    light = bpy.data.lights.new("area", "AREA")
    light.energy = power
    light.size = size
    obj = bpy.data.objects.new("area", light)
    obj.location = location
    obj.rotation_euler = (-Vector(location)).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(obj)


def render(build, t, color, size, path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    deep = "".join(f"{int(int(color[i:i + 2], 16) * 0.55):02X}" for i in (0, 2, 4))
    build({
        "accent": material("accent", color, 0.3, coat=0.6),
        "deep": material("deep", deep, 0.36, coat=0.4),
        "paper": material("paper", "F2F3F6", 0.34, coat=0.25),
        "line": material("line", "B9BECA", 0.45),
    }, t)
    camera = bpy.data.cameras.new("camera")
    camera.lens = 135
    cam = bpy.data.objects.new("camera", camera)
    azimuth, elevation, distance = math.radians(-24), math.radians(19), 15.5
    cam.location = (distance * math.cos(elevation) * math.sin(azimuth),
                    -distance * math.cos(elevation) * math.cos(azimuth),
                    distance * math.sin(elevation))
    cam.rotation_euler = (-cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(cam)
    scene.camera = cam
    area(scene, (-4, -3.5, 4.5), 330, 2.6)
    area(scene, (5, -2.5, 1.0), 90, 4.0)
    area(scene, (1.5, 3.5, 3.0), 240, 1.6)
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (1, 1, 1, 1)
    background.inputs["Strength"].default_value = 0.3
    scene.world = world
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.view_settings.view_transform = "Standard"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)


FRAMES = 12


def pixels(path):
    image = bpy.data.images.load(path)
    width, height = image.size
    data = np.empty(width * height * 4, dtype=np.float32)
    image.pixels.foreach_get(data)
    bpy.data.images.remove(image)
    return data.reshape(height, width, 4)


def strip(name, build, accent, color, size, frames):
    """Les images côte à côte : le CSS les fait défiler au survol."""
    shots = []
    for i in range(frames):
        path = os.path.join(tempfile.gettempdir(), f"p2pshare-art-{i}.png")
        t = i / max(1, frames - 1)
        render(build, t * t * (3 - 2 * t), color, size, path)
        shots.append(pixels(path))
        os.remove(path)
    sheet_ = np.concatenate(shots, axis=1)
    image = bpy.data.images.new(name, sheet_.shape[1], sheet_.shape[0], alpha=True)
    image.pixels.foreach_set(sheet_.ravel())
    image.filepath_raw = os.path.join(OUT, f"{name}-{accent}.webp")
    image.file_format = "WEBP"
    image.save(quality=88)


os.makedirs(OUT, exist_ok=True)
for accent, color in ACCENTS.items():
    if ONLY and accent != ONLY:
        continue
    for name, build in (("files", files), ("folder", folder), ("text", text), ("receive", receive)):
        strip(name, build, accent, color, 240, FRAMES)
    strip("pc", pc, accent, color, 160, 1)
