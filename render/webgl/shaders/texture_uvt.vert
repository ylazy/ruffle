#version 100

#ifdef GL_FRAGMENT_PRECISION_HIGH
    precision highp float;
#else
    precision mediump float;
#endif

uniform mat4 view_matrix;
uniform mat4 world_matrix;

attribute vec2 position;
attribute vec3 uv;

varying vec3 frag_uv;

void main() {
    frag_uv = uv;
    gl_Position = view_matrix * world_matrix * vec4(position, 0.0, 1.0);
}
