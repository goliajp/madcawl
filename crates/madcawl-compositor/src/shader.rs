//! The one pipeline's shaders, compiled once when a compositor is made.
//! Each instance covers its box of whole pixels with two triangles; the
//! fragment works out how much of its pixel the shape covers (a
//! rectangle and the clip by exact area, a convex quad by its four edge
//! distances, a dot by its radius, a glyph from its atlas page) and
//! draws the premultiplied color through that coverage.

pub const SOURCE: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct Inst {
    float4 a;
    float4 b;
    float4 color;
    float4 clip;
    float4 bbox;
    uint4 kind;
};

struct Out {
    float4 pos [[position]];
    uint inst [[flat]];
};

vertex Out vs(uint vid [[vertex_id]], uint iid [[instance_id]],
              const device Inst* insts [[buffer(0)]], constant float2& size [[buffer(1)]]) {
    Inst i = insts[iid];
    float2 corner = float2((vid == 1 || vid == 2 || vid == 4) ? 1.0 : 0.0,
                           (vid == 2 || vid == 4 || vid == 5) ? 1.0 : 0.0);
    float2 p = mix(i.bbox.xy, i.bbox.zw, corner);
    Out o;
    o.pos = float4(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
    o.inst = iid;
    return o;
}

static float axis(float lo, float hi, float c) {
    return clamp(min(c + 0.5, hi) - max(c - 0.5, lo), 0.0, 1.0);
}

static float edge(float2 p, float2 q, float2 c) {
    float2 d = q - p;
    float l = length(d);
    if (l < 1e-6) {
        return 1.0;
    }
    return clamp((d.x * (c.y - p.y) - d.y * (c.x - p.x)) / l + 0.5, 0.0, 1.0);
}

fragment float4 fs(Out in [[stage_in]], const device Inst* insts [[buffer(0)]],
                   texture2d<float, access::read> page [[texture(0)]]) {
    Inst i = insts[in.inst];
    float2 c = in.pos.xy;
    float cov = axis(i.clip.x, i.clip.z, c.x) * axis(i.clip.y, i.clip.w, c.y);
    uint k = i.kind.x;
    if (k == 0) {
        cov *= axis(i.a.x, i.a.z, c.x) * axis(i.a.y, i.a.w, c.y);
    } else if (k == 1) {
        cov *= edge(i.a.xy, i.a.zw, c) * edge(i.a.zw, i.b.xy, c) * edge(i.b.xy, i.b.zw, c) * edge(i.b.zw, i.a.xy, c);
    } else if (k == 2) {
        float2 rel = floor(c - i.a.xy);
        if (rel.x < 0.0 || rel.y < 0.0 || rel.x >= i.a.z - i.a.x || rel.y >= i.a.w - i.a.y) {
            cov = 0.0;
        } else {
            cov *= page.read(uint2(i.b.xy + rel)).r;
        }
    } else {
        cov *= clamp(i.a.z - distance(c, i.a.xy) + 0.5, 0.0, 1.0);
    }
    return i.color * cov;
}
"#;
