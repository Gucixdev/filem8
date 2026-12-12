# fm8-convert

Offline format conversion for filem8. Nothing is uploaded; the source is never touched; an existing file is never
replaced (`a.png`, then `a (1).png`).

    options(paths, &tools)   targets every selected file can reach, most common first
    locked(paths, &tools)    tools that are missing but would add targets (for an install hint)
    plan(src, target, &tools, &settings) -> Plan     fixes the output name and the command
    run(&plan) -> output path

| kind | route |
|---|---|
| image -> png | own decoders from fm8-codec (png, jpg, gif, bmp, qoi, tga, pnm, tiff, ico, hdr) |
| other image targets | ImageMagick (`magick`, else `convert`) |
| audio, video | ffmpeg |
| csv <-> tsv | own |

A route whose tool is not on PATH is hidden, not offered broken. Settings: JPEG-style quality, longest edge, output
folder. Tests run the real tools and print `SKIPPED` when one is missing: `cargo test -p fm8-convert`.
