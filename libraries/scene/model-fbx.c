#include "ufbx.h"
#include <stdlib.h>
#include <math.h>

__attribute__((import_module("env"), import_name("part"))) extern void part(int material);
__attribute__((import_module("env"), import_name("attribute"))) extern void attribute(int kind, float *data, size_t count, float weight);
__attribute__((import_module("env"), import_name("joint"))) extern void joint(int id, const ufbx_matrix *matrix);
__attribute__((import_module("env"), import_name("surface"))) extern void surface(const float *values);
__attribute__((import_module("env"), import_name("image"))) extern void image(int normal, const char *name, size_t length, const void *bytes, size_t size);
__attribute__((import_module("env"), import_name("object"))) extern void object(int parent, const char *name, size_t length, const ufbx_transform *transform);
__attribute__((import_module("env"), import_name("clip"))) extern void clip(const char *name, size_t length);
__attribute__((import_module("env"), import_name("track"))) extern void track(int node, int path, size_t count, size_t width, float *times, float *values);

__attribute__((export_name("allocate"))) void *allocate(size_t size) {
    void *p = malloc(size);
    if (!p) __builtin_trap();
    return p;
}

static void *array(size_t count, size_t width) {
    if (count > 30000000 || width > 134217728 / (count ? count : 1)) __builtin_trap();
    return allocate(count * width);
}

static void texture(ufbx_texture *t, int normal) {
    if (!t) return;
    ufbx_string name = t->relative_filename.length ? t->relative_filename : t->filename;
    image(normal, name.data, name.length, t->content.data, t->content.size);
}

static void material(ufbx_material *m) {
    ufbx_material_pbr_maps p = m->pbr;
    ufbx_vec3 c = p.base_color.value_vec3;
    float f = p.base_factor.has_value ? p.base_factor.value_real : 1;
    ufbx_prop *opacity = ufbx_find_prop(&m->props, "Opacity");
    float alpha = opacity ? opacity->value_real : p.opacity.has_value ? p.opacity.value_real : 1 - m->fbx.transparency_factor.value_real;
    float values[] = {c.x*f,c.y*f,c.z*f,alpha,
        p.roughness.has_value ? p.roughness.value_real : 1, p.metalness.value_real};
    surface(values);
    texture(p.base_color.texture, 0);
    texture(p.normal_map.texture, 1);
}

static void geometry(ufbx_node *n) {
    ufbx_mesh *m = n->mesh;
    ufbx_skin_deformer *skin = m->skin_deformers.count ? m->skin_deformers.data[0] : NULL;
    if (skin) for (size_t i = 0; i < skin->clusters.count; i++) {
        ufbx_skin_cluster *c = skin->clusters.data[i];
        joint(c->bone_node ? c->bone_node->typed_id : n->typed_id, &c->geometry_to_bone);
    }
    for (size_t p = 0; p < m->material_parts.count; p++) {
        ufbx_mesh_part group = m->material_parts.data[p];
        size_t count = group.num_triangles * 3;
        if (!count) continue;
        part(p < n->materials.count ? (int)n->materials.data[p]->typed_id : -1);
        uint32_t *indices = array(count, sizeof(uint32_t));
        size_t at = 0;
        for (size_t f = 0; f < group.num_faces; f++) {
            ufbx_face face = m->faces.data[group.face_indices.data[f]];
            if (face.num_indices >= 3) at += 3 * ufbx_triangulate_face(indices + at, count - at, m, face);
        }
        if (at != count) __builtin_trap();
        float *data = array(count, 4 * sizeof(float));
        for (size_t i = 0; i < count; i++) ((ufbx_vec3*)data)[i] = ufbx_get_vertex_vec3(&m->vertex_position, indices[i]);
        attribute(0, data, count * 3, 0);
        if (m->vertex_normal.exists) {
            for (size_t i = 0; i < count; i++) ((ufbx_vec3*)data)[i] = ufbx_get_vertex_vec3(&m->vertex_normal, indices[i]);
            attribute(1, data, count * 3, 0);
        }
        if (m->vertex_uv.exists) {
            for (size_t i = 0; i < count; i++) ((ufbx_vec2*)data)[i] = ufbx_get_vertex_vec2(&m->vertex_uv, indices[i]);
            attribute(2, data, count * 2, 0);
        }
        if (m->vertex_color.exists) {
            for (size_t i = 0; i < count; i++) ((ufbx_vec4*)data)[i] = ufbx_get_vertex_vec4(&m->vertex_color, indices[i]);
            attribute(3, data, count * 4, 0);
        }
        for (size_t i = 0; i < count; i++) indices[i] = m->vertex_indices.data[indices[i]];
        if (skin) for (int k = 0; k < (skin->max_weights_per_vertex > 4 ? 4 : 2); k++) {
            for (size_t i = 0; i < count; i++) {
                ufbx_skin_vertex v = skin->vertices.data[indices[i]];
                for (unsigned j = 0; j < 4; j++) {
                    unsigned b = k / 2 * 4 + j;
                    ufbx_skin_weight w = b < v.num_weights ? skin->weights.data[v.weight_begin + b] : (ufbx_skin_weight){0};
                    data[i * 4 + j] = k % 2 ? w.weight : w.cluster_index;
                }
            }
            attribute(4 + k, data, count * 4, 0);
        }
        for (size_t d = 0; d < m->blend_deformers.count; d++) {
            ufbx_blend_deformer *blend = m->blend_deformers.data[d];
            for (size_t j = 0; j < blend->channels.count; j++) {
                ufbx_blend_channel *c = blend->channels.data[j];
                if (!c->target_shape) continue;
                for (size_t i = 0; i < count; i++) ((ufbx_vec3*)data)[i] = ufbx_get_blend_shape_vertex_offset(c->target_shape, indices[i]);
                attribute(8, data, count * 3, c->weight);
            }
        }
        free(data);
        free(indices);
    }
}

static void movement(ufbx_scene *scene, ufbx_anim_stack *stack) {
    ufbx_bake_opts opts = {0};
    opts.trim_start_time = true;
    opts.resample_rate = 60;
    opts.temp_allocator.memory_limit = opts.result_allocator.memory_limit = 64000000;
    ufbx_baked_anim *anim = ufbx_bake_anim(scene, stack->anim, &opts, NULL);
    if (!anim) __builtin_trap();
    clip(stack->name.data, stack->name.length);
    for (size_t i = 0; i < anim->nodes.count; i++) {
        ufbx_baked_node n = anim->nodes.data[i];
        for (int k = 0; k < 3; k++) {
            ufbx_baked_vec3_list keys = k == 0 ? n.translation_keys : n.scale_keys;
            size_t count = k == 1 ? n.rotation_keys.count : keys.count, width = k == 1 ? 4 : 3;
            if (!count) continue;
            float *times = array(count, 4), *values = array(count, 4 * width);
            for (size_t j = 0; j < count; j++) {
                if (k == 1) {
                    times[j] = n.rotation_keys.data[j].time;
                    ((ufbx_quat*)values)[j] = n.rotation_keys.data[j].value;
                } else {
                    times[j] = keys.data[j].time;
                    ((ufbx_vec3*)values)[j] = keys.data[j].value;
                }
            }
            track(n.typed_id, k, count, width, times, values);
            free(times);
            free(values);
        }
    }
    ufbx_free_baked_anim(anim);
    for (size_t i = 0; i < scene->nodes.count; i++) {
        ufbx_mesh *m = scene->nodes.data[i]->mesh;
        if (!m || !m->blend_deformers.count) continue;
        size_t width = 0;
        for (size_t d = 0; d < m->blend_deformers.count; d++) width += m->blend_deformers.data[d]->channels.count;
        if (!width) continue;
        double duration = stack->time_end - stack->time_begin;
        if (!(duration > 0 && duration < 86400)) continue;
        size_t count = (size_t)ceil(duration * 30) + 1;
        float *times = array(count, 4), *values = array(count, 4 * width);
        size_t at = 0;
        for (size_t f = 0; f < count; f++) {
            times[f] = duration * f / (count - 1);
            for (size_t d = 0; d < m->blend_deformers.count; d++) {
                ufbx_blend_deformer *blend = m->blend_deformers.data[d];
                for (size_t j = 0; j < blend->channels.count; j++) {
                    ufbx_blend_channel *c = blend->channels.data[j];
                    if (c->target_shape) values[at++] = ufbx_evaluate_blend_weight(stack->anim, c, stack->time_begin + times[f]);
                }
            }
        }
        if (at) track(i, 3, count, at / count, times, values);
        free(times);
        free(values);
    }
}

__attribute__((export_name("load"))) int load(void *bytes, size_t size) {
    ufbx_load_opts opts = {0};
    opts.target_axes = ufbx_axes_right_handed_y_up;
    opts.target_unit_meters = 1;
    opts.geometry_transform_handling = UFBX_GEOMETRY_TRANSFORM_HANDLING_HELPER_NODES;
    opts.inherit_mode_handling = UFBX_INHERIT_MODE_HANDLING_HELPER_NODES;
    opts.generate_missing_normals = true;
    opts.temp_allocator.memory_limit = opts.result_allocator.memory_limit = 256000000;
    ufbx_scene *scene = ufbx_load_memory(bytes, size, &opts, NULL);
    free(bytes);
    if (!scene) return 0;
    for (size_t i = 0; i < scene->materials.count; i++) material(scene->materials.data[i]);
    for (size_t i = 0; i < scene->nodes.count; i++) {
        ufbx_node *n = scene->nodes.data[i];
        object(n->parent ? (int)n->parent->typed_id : -1, n->name.data, n->name.length, &n->local_transform);
        if (n->mesh) geometry(n);
    }
    for (size_t i = 0; i < scene->anim_stacks.count; i++) movement(scene, scene->anim_stacks.data[i]);
    ufbx_free_scene(scene);
    return 1;
}
