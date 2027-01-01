
import bpy, math, sys
from mathutils import Vector
args=sys.argv[sys.argv.index("--")+1:]
mode,out=args[0],args[1]; S=int(args[2]); RX,RY=int(args[3]),int(args[4])
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene; sc.render.engine="CYCLES"; sc.cycles.device="CPU"; sc.cycles.samples=S; sc.cycles.use_denoising=True
sc.render.resolution_x=RX; sc.render.resolution_y=RY; sc.render.filepath=out; sc.render.image_settings.file_format="PNG"
sc.view_settings.view_transform="AgX"; sc.view_settings.look="AgX - Medium High Contrast"
w=bpy.data.worlds.new("w"); sc.world=w; w.use_nodes=True; w.node_tree.nodes["Background"].inputs[0].default_value=(0.75,0.82,0.95,1); w.node_tree.nodes["Background"].inputs[1].default_value=0.45
def mat(n,c,r,m=0.0):
    x=bpy.data.materials.new(n); x.use_nodes=True; b=x.node_tree.nodes["Principled BSDF"]; b.inputs["Base Color"].default_value=(*c,1); b.inputs["Roughness"].default_value=r; b.inputs["Metallic"].default_value=m; return x
def lin(h): return tuple(((int(h[i:i+2],16)/255)+0.055)**2.4/1.055**2.4 for i in (1,3,5))
def part(f,c,loc,rot=(0,0,0)):
    bpy.ops.wm.stl_import(filepath=f); o=bpy.context.selected_objects[0]
    for v in o.data.vertices: v.co-=Vector((45,28,0))
    o.location=loc; o.rotation_euler=[math.radians(a) for a in rot]
    for p in o.data.polygons: p.use_smooth=False
    o.data.materials.append(mat(f,lin(c),0.42)); return o
bpy.ops.mesh.primitive_plane_add(size=6000); bpy.context.object.data.materials.append(mat("floor",lin("#dfe5ee"),0.75))
def area(loc,size,e,target=(0,0,0)):
    l=bpy.data.lights.new("a","AREA"); l.energy=e; l.size=size; o=bpy.data.objects.new("a",l); sc.collection.objects.link(o); o.location=loc; o.rotation_euler=(Vector(target)-Vector(loc)).to_track_quat("-Z","Y").to_euler()
area((-160,140,190),110,900000); area((210,-120,150),140,260000); area((0,260,90),90,350000)
if mode=="hero":
    part("v3.stl","#2f6fed",(0,0,0)); tgt=(0,-2,2); pos=(-38,-128,118); lens=58
else:
    for i,(f,c) in enumerate((("v1.stl","#8fa3bf"),("v2.stl","#4fa3a5"),("v3.stl","#2f6fed"))): part(f,c,(-58+58*i,60-60*i,0))
    tgt=(4,-4,0); pos=(-50,-300,290); lens=52
cam=bpy.data.cameras.new("c"); cam.lens=lens; cam.clip_end=10000; c=bpy.data.objects.new("c",cam); sc.collection.objects.link(c); c.location=pos; c.rotation_euler=(Vector(tgt)-Vector(pos)).to_track_quat("-Z","Y").to_euler(); sc.camera=c
cam.dof.use_dof=False
bpy.ops.render.render(write_still=True)
