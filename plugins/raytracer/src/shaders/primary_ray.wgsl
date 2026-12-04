// Both ray targets use the same camera frustum and transparency depth range.
struct PrimaryRay {
    ray: Ray,
    distance: f32,
}

fn primary_ray(pixel: vec2<f32>) -> PrimaryRay {
    let uv = (pixel + vec2<f32>(0.5)) / uniforms.viewport.xy;
    let ndc = vec2<f32>(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y);
    let p = uniforms.proj_matrix;
    let xy = ndc / vec2<f32>(p[0][0], p[1][1]);
    var origin = vec3<f32>(0.0);
    var direction = normalize(vec3<f32>(xy, -1.0));
    if p[3][3] == 1.0 && p[2][2] < 0.0 {
        origin = vec3<f32>(xy, 0.0);
        direction = vec3<f32>(0.0, 0.0, -1.0);
    }
    let distance_scale = -1.0 / direction.z;
    origin += direction * (uniforms.clip_near * distance_scale);
    let world = uniforms.view_inv_matrix;
    return PrimaryRay(Ray((world * vec4<f32>(origin, 1.0)).xyz,
                          normalize((world * vec4<f32>(direction, 0.0)).xyz)),
                      (uniforms.clip_far - uniforms.clip_near) * distance_scale);
}
