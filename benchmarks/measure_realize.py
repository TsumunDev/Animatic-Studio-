"""A/B probe on a fresh process. Do not save."""
import bpy
for tree in bpy.data.node_groups:
    if tree.name.startswith(('Animatic Studio | Instances', 'Geonexis | Instances')):
        src = next(n for n in tree.nodes if n.type == 'INSTANCE_ON_POINTS')
        dst = next(n for n in tree.nodes if n.type == 'GROUP_OUTPUT')
        realize = tree.nodes.new("GeometryNodeRealizeInstances")
        tree.links.new(src.outputs[0], realize.inputs[0])
        tree.links.new(realize.outputs[0], dst.inputs[0])
