<!-- Adapted from yuxbie/engine (Sentez Engine), owner's permission -->
# Purna PBR pack

From the repository root with Python 3.11+, NumPy and Pillow:

    python tools/gen_textures.py target/textures
    python tools/pack_materials.py target/textures

The resulting PNG stores two 128×128 RGBA layers per material, in the order of `purna_core::MATERIALS`. Never reorder serialized IDs. Even layers store sRGB albedo and linear roughness; odd layers store tangent normals and metalness. Plastic, Glass and Neon have constant layers. See ../../CREDITS.md.
