struct Uniforms {
  mvp: mat4x4f,
  model: mat4x4f,
  lightDir: vec3f,
  time: f32,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexInput {
  @location(0) position: vec3f,
  @location(1) normal: vec3f,
  @location(2) uv: vec2f,
  @location(3) color: vec4f,
};

struct VertexOutput {
  @builtin(position) clip_position: vec4f,
  @location(0) world_normal: vec3f,
  @location(1) uv: vec2f,
  @location(2) color: vec4f,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
  var output: VertexOutput;
  output.clip_position = uniforms.mvp * vec4f(input.position, 1.0);
  output.world_normal = (uniforms.model * vec4f(input.normal, 0.0)).xyz;
  output.uv = input.uv;
  output.color = input.color;
  return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
  let normal = normalize(input.world_normal);
  let light = normalize(uniforms.lightDir);
  let ambient = 0.3;
  let diffuse = max(dot(normal, light), 0.0) * 0.7;
  let brightness = ambient + diffuse;
  return vec4f(input.color.rgb * brightness, 1.0);
}
