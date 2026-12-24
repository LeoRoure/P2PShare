# Logo 3D de P2P Share : deux appareils reliés par un trajet, sur une tuile cobalt.
#   blender -b --factory-startup -P icons/logo.py
import math
import os

import bmesh
import bpy
from mathutils import Euler, Vector

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "logo.png")


def linear(hex_color):
    def channel(c):
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

    return tuple(channel(int(hex_color[i:i + 2], 16) / 255) for i in (0, 2, 4)) + (1.0,)


def material(name, color, roughness):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = linear(color)
    shader.inputs["Roughness"].default_value = roughness
    return mat


def finish(obj, mat, bevel=0.0):
    obj.data.materials.append(mat)
    if bevel:
        mod = obj.modifiers.new("bevel", "BEVEL")
        mod.width = bevel
        mod.segments = 8
        mod.limit_method = "ANGLE"
    for polygon in obj.data.polygons:
        polygon.use_smooth = True
    return obj


def slab(half, radius, depth, mat):
    """Carré à coins arrondis, extrudé vers l'arrière."""
    bm = bmesh.new()
    points = []
    for cx, cy, start in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for step in range(25):
            a = math.radians(start + step * 90 / 24)
            points.append((cx * (half - radius) + radius * math.cos(a),
                           cy * (half - radius) + radius * math.sin(a)))
    face = bm.faces.new([bm.verts.new((x, y, 0)) for x, y in points])
    extruded = bmesh.ops.extrude_face_region(bm, geom=[face])
    for v in (e for e in extruded["geom"] if isinstance(e, bmesh.types.BMVert)):
        v.co.z = -depth
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new("slab")
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new("slab", mesh)
    bpy.context.collection.objects.link(obj)
    return finish(obj, mat, 0.09)


def node(x, y, mat, core):
    bpy.ops.mesh.primitive_cylinder_add(vertices=96, radius=0.36, depth=0.30, location=(x, y, 0.15))
    finish(bpy.context.object, mat, 0.12)
    bpy.ops.mesh.primitive_cylinder_add(vertices=64, radius=0.13, depth=0.06, location=(x, y, 0.31))
    finish(bpy.context.object, core, 0.025)


def route(start, end, mat):
    curve = bpy.data.curves.new("route", "CURVE")
    curve.dimensions = "3D"
    curve.resolution_u = 64
    curve.bevel_depth = 0.12
    curve.bevel_resolution = 12
    spline = curve.splines.new("BEZIER")
    spline.bezier_points.add(1)
    a, b = spline.bezier_points
    z = 0.14
    a.co = Vector((*start, z))
    b.co = Vector((*end, z))
    a.handle_left_type = a.handle_right_type = "FREE"
    b.handle_left_type = b.handle_right_type = "FREE"
    a.handle_right = Vector((start[0] + 1.15, start[1], z))
    a.handle_left = Vector((start[0] - 0.2, start[1], z))
    b.handle_left = Vector((end[0] - 1.15, end[1], z))
    b.handle_right = Vector((end[0] + 0.2, end[1], z))
    obj = bpy.data.objects.new("route", curve)
    bpy.context.collection.objects.link(obj)
    obj.data.materials.append(mat)


bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
cobalt = material("cobalt", "2F4FD8", 0.38)
ceramic = material("ceramic", "F4F5F7", 0.28)
slab(1.5, 0.66, 0.42, cobalt)
low, high = (-0.72, -0.62), (0.72, 0.62)
route(low, high, ceramic)
node(*low, ceramic, cobalt)
node(*high, ceramic, cobalt)

camera = bpy.data.cameras.new("camera")
camera.type = "ORTHO"
camera.ortho_scale = 3.22
cam = bpy.data.objects.new("camera", camera)
# Vue légèrement de dessous et de côté : la tranche de la tuile reste visible.
cam.rotation_euler = Euler((math.radians(14), math.radians(-10), 0))
cam.location = Vector((0, 0, -0.08)) + cam.rotation_euler.to_matrix() @ Vector((0, 0, 8))
scene.collection.objects.link(cam)
scene.camera = cam


def area(location, power, size):
    light = bpy.data.lights.new("area", "AREA")
    light.energy = power
    light.size = size
    obj = bpy.data.objects.new("area", light)
    obj.location = location
    obj.rotation_euler = (-Vector(location)).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(obj)


area((-3.0, 3.2, 3.6), 190, 2.2)
area((3.6, -0.6, 3.0), 45, 4.0)
world = bpy.data.worlds.new("world")
world.use_nodes = True
background = world.node_tree.nodes["Background"]
background.inputs["Color"].default_value = (1, 1, 1, 1)
background.inputs["Strength"].default_value = 0.38
scene.world = world

scene.render.engine = "CYCLES"
scene.cycles.samples = 192
scene.render.film_transparent = True
scene.render.resolution_x = scene.render.resolution_y = 1024
scene.view_settings.view_transform = "Standard"
scene.render.filepath = OUT
bpy.ops.render.render(write_still=True)
