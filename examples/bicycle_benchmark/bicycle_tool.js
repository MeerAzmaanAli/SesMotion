function build(args, scene) {
    const spokes = args.spokes || 12;
    const cmds = [];

    const fx = 1300;
    const fy = 620;
    const Z = 3.1;
    const t0 = 1.7;
    const t1 = 2.9;

    function zoom_x(x) { return 960 + (x - fx) * Z; }
    function zoom_y(y) { return 540 + (y - fy) * Z; }
    function px(v) { return (Math.round((v / 1920) * 10000) / 100) + "%"; }
    function py(v) { return (Math.round((v / 1080) * 10000) / 100) + "%"; }

    function add_wheel(prefix, cx, cy, r, is_front) {
        const d = r * 2;
        const zx = zoom_x(cx);
        const zy = zoom_y(cy);
        const zd = d * Z;

        // Outer tyre (#8a8784)
        cmds.push(cmd.add(prefix + "_tyre", "ellipse", {
            x: px(cx), y: py(cy), width: px(d), height: py(d),
            fill: "#EEE8D8", stroke: "#8A8784", stroke_width: 18
        }, {
            anims: [
                { track: { prop: "x", keyframes: [{ t: 0.0, value: px(cx), ease: "linear" }, { t: t0, value: px(cx), ease: "in_out_cubic" }, { t: t1, value: px(zx) }] } },
                { track: { prop: "y", keyframes: [{ t: 0.0, value: py(cy), ease: "linear" }, { t: t0, value: py(cy), ease: "in_out_cubic" }, { t: t1, value: py(zy) }] } },
                { track: { prop: "width", keyframes: [{ t: 0.0, value: px(d), ease: "linear" }, { t: t0, value: px(d), ease: "in_out_cubic" }, { t: t1, value: px(zd) }] } },
                { track: { prop: "height", keyframes: [{ t: 0.0, value: py(d), ease: "linear" }, { t: t0, value: py(d), ease: "in_out_cubic" }, { t: t1, value: py(zd) }] } }
            ]
        }));

        // Inner rim (#363636)
        const rim_d = d - 44;
        const zrim_d = rim_d * Z;
        cmds.push(cmd.add(prefix + "_rim", "ellipse", {
            x: px(cx), y: py(cy), width: px(rim_d), height: py(rim_d),
            fill: "#00000000", stroke: "#363636", stroke_width: 4
        }, {
            anims: [
                { track: { prop: "x", keyframes: [{ t: 0.0, value: px(cx), ease: "linear" }, { t: t0, value: px(cx), ease: "in_out_cubic" }, { t: t1, value: px(zx) }] } },
                { track: { prop: "y", keyframes: [{ t: 0.0, value: py(cy), ease: "linear" }, { t: t0, value: py(cy), ease: "in_out_cubic" }, { t: t1, value: py(zy) }] } },
                { track: { prop: "width", keyframes: [{ t: 0.0, value: px(rim_d), ease: "linear" }, { t: t0, value: px(rim_d), ease: "in_out_cubic" }, { t: t1, value: px(zrim_d) }] } },
                { track: { prop: "height", keyframes: [{ t: 0.0, value: py(rim_d), ease: "linear" }, { t: t0, value: py(rim_d), ease: "in_out_cubic" }, { t: t1, value: py(zrim_d) }] } }
            ]
        }));

        // Rotating spokes (#8a8784)
        const spoke_r = r - 24;
        for (let i = 0; i < spokes; i++) {
            const a = (i / spokes) * Math.TAU;
            const dx = Math.cos(a) * spoke_r;
            const dy = Math.sin(a) * spoke_r;
            cmds.push(cmd.add(prefix + "_spoke_" + i, "line", {
                x: px(cx), y: py(cy), x2: px(dx), y2: py(dy),
                stroke: "#8A8784", stroke_width: 3
            }, {
                anims: [
                    { track: { prop: "rotation", keyframes: [{ t: 0.0, value: 0.0, ease: "linear" }, { t: 3.0, value: 1080.0 }] } },
                    { track: { prop: "x", keyframes: [{ t: 0.0, value: px(cx), ease: "linear" }, { t: t0, value: px(cx), ease: "in_out_cubic" }, { t: t1, value: px(zx) }] } },
                    { track: { prop: "y", keyframes: [{ t: 0.0, value: py(cy), ease: "linear" }, { t: t0, value: py(cy), ease: "in_out_cubic" }, { t: t1, value: py(zy) }] } },
                    { track: { prop: "x2", keyframes: [{ t: 0.0, value: px(dx), ease: "linear" }, { t: t0, value: px(dx), ease: "in_out_cubic" }, { t: t1, value: px(dx * Z) }] } },
                    { track: { prop: "y2", keyframes: [{ t: 0.0, value: py(dy), ease: "linear" }, { t: t0, value: py(dy), ease: "in_out_cubic" }, { t: t1, value: py(dy * Z) }] } }
                ]
            }));
        }

        // Hub (#363636)
        const hub_d = is_front ? 34 : 28;
        const zhub_d = hub_d * Z;
        cmds.push(cmd.add(prefix + "_hub", "ellipse", {
            x: px(cx), y: py(cy), width: px(hub_d), height: py(hub_d),
            fill: "#363636"
        }, {
            anims: [
                { track: { prop: "x", keyframes: [{ t: 0.0, value: px(cx), ease: "linear" }, { t: t0, value: px(cx), ease: "in_out_cubic" }, { t: t1, value: px(zx) }] } },
                { track: { prop: "y", keyframes: [{ t: 0.0, value: py(cy), ease: "linear" }, { t: t0, value: py(cy), ease: "in_out_cubic" }, { t: t1, value: py(zy) }] } },
                { track: { prop: "width", keyframes: [{ t: 0.0, value: px(hub_d), ease: "linear" }, { t: t0, value: px(hub_d), ease: "in_out_cubic" }, { t: t1, value: px(zhub_d) }] } },
                { track: { prop: "height", keyframes: [{ t: 0.0, value: py(hub_d), ease: "linear" }, { t: t0, value: py(hub_d), ease: "in_out_cubic" }, { t: t1, value: py(zhub_d) }] } }
            ]
        }));
    }

    add_wheel("rear_wheel", 620, 620, 140, false);
    add_wheel("front_wheel", 1300, 620, 140, true);

    // Abstract bicycle body (#363636)
    const frame_parts = [
        ["frame_chainstay", 620, 620, 300, 0, "#363636", 10],
        ["frame_seatstay", 620, 620, 220, -200, "#363636", 8],
        ["frame_seattube", 920, 620, -80, -200, "#363636", 11],
        ["frame_downtube", 920, 620, 270, -220, "#363636", 12],
        ["frame_toptube", 840, 420, 350, -20, "#363636", 11],
        ["frame_fork", 1190, 400, 110, 220, "#363636", 11],
        ["frame_seatpost", 840, 420, -18, -48, "#363636", 8],
        ["frame_saddle", 782, 372, 76, 0, "#363636", 12],
        ["frame_stem", 1190, 400, -12, -55, "#363636", 8],
        ["frame_bar", 1178, 345, 58, 8, "#363636", 10]
    ];

    for (let i = 0; i < frame_parts.length; i++) {
        const p = frame_parts[i];
        const x1 = p[1];
        const y1 = p[2];
        const dx = p[3];
        const dy = p[4];
        cmds.push(cmd.add(p[0], "line", {
            x: px(x1), y: py(y1), x2: px(dx), y2: py(dy),
            stroke: p[5], stroke_width: p[6]
        }, {
            anims: [
                { track: { prop: "x", keyframes: [{ t: 0.0, value: px(x1), ease: "linear" }, { t: t0, value: px(x1), ease: "in_out_cubic" }, { t: t1, value: px(zoom_x(x1)) }] } },
                { track: { prop: "y", keyframes: [{ t: 0.0, value: py(y1), ease: "linear" }, { t: t0, value: py(y1), ease: "in_out_cubic" }, { t: t1, value: px(zoom_y(y1)) }] } },
                { track: { prop: "x2", keyframes: [{ t: 0.0, value: px(dx), ease: "linear" }, { t: t0, value: px(dx), ease: "in_out_cubic" }, { t: t1, value: px(dx * Z) }] } },
                { track: { prop: "y2", keyframes: [{ t: 0.0, value: py(dy), ease: "linear" }, { t: t0, value: py(dy), ease: "in_out_cubic" }, { t: t1, value: py(dy * Z) }] } }
            ]
        }));
    }

    // Crankset (#363636)
    cmds.push(cmd.add("frame_crank", "ellipse", {
        x: px(920), y: py(620), width: px(68), height: py(68),
        fill: "#EEE8D8", stroke: "#363636", stroke_width: 6
    }, {
        anims: [
            { track: { prop: "x", keyframes: [{ t: 0.0, value: px(920), ease: "linear" }, { t: t0, value: px(920), ease: "in_out_cubic" }, { t: t1, value: px(zoom_x(920)) }] } },
            { track: { prop: "y", keyframes: [{ t: 0.0, value: py(620), ease: "linear" }, { t: t0, value: py(620), ease: "in_out_cubic" }, { t: t1, value: py(zoom_y(620)) }] } },
            { track: { prop: "width", keyframes: [{ t: 0.0, value: px(68), ease: "linear" }, { t: t0, value: px(68), ease: "in_out_cubic" }, { t: t1, value: px(68 * Z) }] } },
            { track: { prop: "height", keyframes: [{ t: 0.0, value: py(68), ease: "linear" }, { t: t0, value: py(68), ease: "in_out_cubic" }, { t: t1, value: py(68 * Z) }] } }
        ]
    }));

    return cmds;
}
