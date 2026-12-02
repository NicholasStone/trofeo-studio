// CPU backdrop -> full-resolution separable Gaussian -> premultiplied card surface.
struct Params { size: vec4<f32>, origin: vec4<f32>, tint: vec4<f32> }
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var dst: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var<uniform> params: Params;
const weights = array<f32,37>(
    0.0333233617, 0.0332078563, 0.0328637365, 0.0322981097, 0.0315225496, 0.0305527027,
    0.0294077635, 0.0281098435, 0.0266832621, 0.0251537931, 0.0235478962, 0.0218919681,
    0.0202116406, 0.0185311509, 0.0168728049, 0.0152565467, 0.0136996436, 0.0122164876,
    0.0108185116, 0.0095142101, 0.0083092539, 0.0072066824, 0.0062071580, 0.0053092636,
    0.0045098266, 0.0038042536, 0.0031868612, 0.0026511903, 0.0021902955, 0.0017970022,
    0.0014641263, 0.0011846568, 0.0009518985, 0.0007595787, 0.0006019203, 0.0004736846,
    0.0003701891
);
fn gaussian(p: vec2<i32>, axis: vec2<i32>) -> vec4<f32> {
    let hi=vec2<i32>(params.size.xy)-vec2<i32>(1);
    var sum=textureLoad(src,clamp(p,vec2<i32>(0),hi),0)*weights[0];
    for(var i=1; i<=36; i++) {
        sum+=(textureLoad(src,clamp(p+axis*i,vec2<i32>(0),hi),0)
            +textureLoad(src,clamp(p-axis*i,vec2<i32>(0),hi),0))*weights[i];
    }
    return sum;
}
@compute @workgroup_size(16,16)
fn blur_x(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x>=u32(params.size.z) || id.y>=u32(params.size.w)+72u {return;}
    let p=vec2<i32>(id.xy)+vec2<i32>(params.origin.xy)-vec2<i32>(0,36);
    if any(p<vec2<i32>(0)) || any(p>=vec2<i32>(params.size.xy)) {return;}
    textureStore(dst,p,gaussian(p,vec2<i32>(1,0)));
}
@compute @workgroup_size(16,16)
fn blur_y(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy>=vec2<u32>(params.size.zw)) {return;}
    let p=vec2<i32>(id.xy)+vec2<i32>(params.origin.xy);
    textureStore(dst,vec2<i32>(id.xy),gaussian(p,vec2<i32>(0,1)));
}
@compute @workgroup_size(16,16)
fn compose(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy>=vec2<u32>(params.size.zw)) {return;}
    let bg=textureLoad(src,vec2<i32>(id.xy),0)*params.tint.a;
    let alpha=floor(params.tint.a*255.*.35)/255.;
    textureStore(dst,vec2<i32>(id.xy),bg*(1.-alpha)+vec4<f32>(params.tint.rgb*alpha,alpha));
}
