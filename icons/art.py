# Objets 3D de l'interface, un jeu par couleur de thème (ui/art/*.webp).
#   blender -b --factory-startup -P icons/art.py
import math
import os

import bmesh
import bpy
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


def sheet(mat, ink, location, rotation):
    paper = prism(rounded(1.5, 1.9, 0.14), 0.07, mat, location, rotation, 0.025)
    for z, width in ((0.55, 0.9), (0.28, 0.9), (0.01, 0.55)):
        line = prism(rounded(width, 0.11, 0.05), 0.03, ink, rotation=(0, 0, 0), bevel=0.012)
        line.parent = paper
        line.location = (-0.45 + width / 2, -0.05, z)


def send(m):
    back = [(-1.45, -0.95), (1.45, -0.95), (1.45, 0.72), (0.12, 0.72), (-0.18, 1.02), (-1.45, 1.02)]
    prism(back, 0.16, m["deep"], (0, 0.34, 0), bevel=0.07)
    sheet(m["paper"], m["line"], (-0.22, 0.14, 0.34), (0, -7, 0))
    sheet(m["paper"], m["accent"], (0.3, -0.04, 0.55), (0, 9, 0))
    prism(rounded(2.96, 1.55, 0.2), 0.2, m["accent"], (0, -0.3, -0.24), (-9, 0, 0), 0.085)
    prism(rounded(0.8, 0.14, 0.069), 0.05, m["paper"], (-0.72, -0.5, -0.48), (-9, 0, 0), 0.02)


ARROW = [(-0.27, 0.72), (0.27, 0.72), (0.27, 0.0), (0.66, 0.0), (0.0, -0.74), (-0.66, 0.0), (-0.27, 0.0)]


def receive(m):
    prism(rounded(2.9, 0.34, 0.14), 1.5, m["paper"], (0, 0.25, -1.02), bevel=0.11)
    for x in (-1.29, 1.29):
        prism(rounded(0.32, 0.9, 0.14), 1.5, m["paper"], (x, 0.25, -0.62), bevel=0.11)
    prism(rounded(2.9, 0.62, 0.16), 0.26, m["paper"], (0, -0.52, -0.86), bevel=0.11)
    prism(rounded(2.9, 0.9, 0.16), 0.26, m["paper"], (0, 0.98, -0.62), bevel=0.11)
    prism(ARROW, 0.46, m["accent"], (0, 0.1, 0.34), (0, 0, 0), 0.14)


def pc(m):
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


def render(name, build, accent, color, size):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    deep = "".join(f"{int(int(color[i:i + 2], 16) * 0.55):02X}" for i in (0, 2, 4))
    build({
        "accent": material("accent", color, 0.3, coat=0.6),
        "deep": material("deep", deep, 0.36, coat=0.4),
        "paper": material("paper", "F2F3F6", 0.34, coat=0.25),
        "line": material("line", "B9BECA", 0.45),
    })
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
    scene.cycles.samples = 128
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.view_settings.view_transform = "Standard"
    scene.render.image_settings.file_format = "WEBP"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.quality = 90
    scene.render.filepath = os.path.join(OUT, f"{name}-{accent}.webp")
    bpy.ops.render.render(write_still=True)


for accent, color in ACCENTS.items():
    if ONLY and accent != ONLY:
        continue
    for name, build, size in (("send", send, 640), ("receive", receive, 560), ("pc", pc, 256)):
        render(name, build, accent, color, size)
