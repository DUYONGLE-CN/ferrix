// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/rbtree.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_RBTREE` instead of the C implementation.
//! The exported ABI and `struct rb_node` layout are unchanged so all existing
//! C callers and the `kernel::rbtree` abstraction continue to work.

use core::ptr::{addr_of_mut, null_mut};
use kernel::bindings;
use kernel::prelude::kunit_tests;

type RbNode = bindings::rb_node;
type RbRoot = bindings::rb_root;
type AugmentRotate =
    unsafe extern "C" fn(old: *mut RbNode, new: *mut RbNode);

const RB_RED: usize = 0;
const RB_BLACK: usize = 1;

#[inline]
unsafe fn rb_color(node: *mut RbNode) -> usize {
    unsafe { ((*node).__rb_parent_color as usize) & 1 }
}

#[inline]
unsafe fn rb_is_red(node: *mut RbNode) -> bool {
    unsafe { rb_color(node) == RB_RED }
}

#[inline]
unsafe fn rb_is_black(node: *mut RbNode) -> bool {
    unsafe { rb_color(node) == RB_BLACK }
}

#[inline]
unsafe fn rb_parent(node: *mut RbNode) -> *mut RbNode {
    unsafe { ((*node).__rb_parent_color as usize & !3usize) as *mut RbNode }
}

#[inline]
unsafe fn rb_parent_from_pc(pc: usize) -> *mut RbNode {
    (pc & !3usize) as *mut RbNode
}

#[inline]
unsafe fn pc_is_black(pc: usize) -> bool {
    pc & 1 == RB_BLACK
}

#[inline]
unsafe fn rb_set_parent_color(node: *mut RbNode, parent: *mut RbNode, color: usize) {
    unsafe {
        (*node).__rb_parent_color = (parent as usize + color) as _;
    }
}

#[inline]
unsafe fn rb_set_parent(node: *mut RbNode, parent: *mut RbNode) {
    unsafe {
        let color = rb_color(node);
        (*node).__rb_parent_color = (parent as usize + color) as _;
    }
}

#[inline]
unsafe fn rb_set_black(node: *mut RbNode) {
    unsafe {
        let pc = (*node).__rb_parent_color as usize;
        (*node).__rb_parent_color = (pc + RB_BLACK) as _;
    }
}

#[inline]
unsafe fn rb_write_left(node: *mut RbNode, val: *mut RbNode) {
    unsafe {
        bindings::rb_write_left(node, val);
    }
}

#[inline]
unsafe fn rb_write_right(node: *mut RbNode, val: *mut RbNode) {
    unsafe {
        bindings::rb_write_right(node, val);
    }
}

#[inline]
unsafe fn rb_write_root(root: *mut RbRoot, val: *mut RbNode) {
    unsafe {
        bindings::rb_write_root(root, val);
    }
}

#[inline]
unsafe fn rb_write_left_rcu(node: *mut RbNode, val: *mut RbNode) {
    unsafe {
        bindings::rb_write_left_rcu(node, val);
    }
}

#[inline]
unsafe fn rb_write_right_rcu(node: *mut RbNode, val: *mut RbNode) {
    unsafe {
        bindings::rb_write_right_rcu(node, val);
    }
}

#[inline]
unsafe fn rb_write_root_rcu(root: *mut RbRoot, val: *mut RbNode) {
    unsafe {
        bindings::rb_write_root_rcu(root, val);
    }
}

#[inline]
unsafe fn rb_change_child(
    old: *mut RbNode,
    new: *mut RbNode,
    parent: *mut RbNode,
    root: *mut RbRoot,
) {
    unsafe {
        if !parent.is_null() {
            if (*parent).rb_left == old {
                rb_write_left(parent, new);
            } else {
                rb_write_right(parent, new);
            }
        } else {
            rb_write_root(root, new);
        }
    }
}

#[inline]
unsafe fn rb_change_child_rcu(
    old: *mut RbNode,
    new: *mut RbNode,
    parent: *mut RbNode,
    root: *mut RbRoot,
) {
    unsafe {
        if !parent.is_null() {
            if (*parent).rb_left == old {
                rb_write_left_rcu(parent, new);
            } else {
                rb_write_right_rcu(parent, new);
            }
        } else {
            rb_write_root_rcu(root, new);
        }
    }
}

#[inline]
unsafe fn rb_rotate_set_parents(
    old: *mut RbNode,
    new: *mut RbNode,
    root: *mut RbRoot,
    color: usize,
) {
    unsafe {
        let parent = rb_parent(old);
        (*new).__rb_parent_color = (*old).__rb_parent_color;
        rb_set_parent_color(old, new, color);
        rb_change_child(old, new, parent, root);
    }
}

unsafe fn rb_insert_internal(
    node: *mut RbNode,
    root: *mut RbRoot,
    augment_rotate: Option<AugmentRotate>,
) {
    unsafe {
        let mut node = node;
        let mut parent = rb_parent(node);

        loop {
            if parent.is_null() {
                rb_set_parent_color(node, null_mut(), RB_BLACK);
                break;
            }

            if rb_is_black(parent) {
                break;
            }

            let gparent = rb_parent(parent);
            let mut tmp = (*gparent).rb_right;

            if parent != tmp {
                /* parent == gparent->rb_left */
                if !tmp.is_null() && rb_is_red(tmp) {
                    rb_set_parent_color(tmp, gparent, RB_BLACK);
                    rb_set_parent_color(parent, gparent, RB_BLACK);
                    node = gparent;
                    parent = rb_parent(node);
                    rb_set_parent_color(node, parent, RB_RED);
                    continue;
                }

                tmp = (*parent).rb_right;
                if node == tmp {
                    tmp = (*node).rb_left;
                    rb_write_right(parent, tmp);
                    rb_write_left(node, parent);
                    if !tmp.is_null() {
                        rb_set_parent_color(tmp, parent, RB_BLACK);
                    }
                    rb_set_parent_color(parent, node, RB_RED);
                    if let Some(f) = augment_rotate {
                        f(parent, node);
                    }
                    parent = node;
                    tmp = (*node).rb_right;
                }

                rb_write_left(gparent, tmp);
                rb_write_right(parent, gparent);
                if !tmp.is_null() {
                    rb_set_parent_color(tmp, gparent, RB_BLACK);
                }
                rb_rotate_set_parents(gparent, parent, root, RB_RED);
                if let Some(f) = augment_rotate {
                    f(gparent, parent);
                }
                break;
            } else {
                /* parent == gparent->rb_right */
                tmp = (*gparent).rb_left;
                if !tmp.is_null() && rb_is_red(tmp) {
                    rb_set_parent_color(tmp, gparent, RB_BLACK);
                    rb_set_parent_color(parent, gparent, RB_BLACK);
                    node = gparent;
                    parent = rb_parent(node);
                    rb_set_parent_color(node, parent, RB_RED);
                    continue;
                }

                tmp = (*parent).rb_left;
                if node == tmp {
                    tmp = (*node).rb_right;
                    rb_write_left(parent, tmp);
                    rb_write_right(node, parent);
                    if !tmp.is_null() {
                        rb_set_parent_color(tmp, parent, RB_BLACK);
                    }
                    rb_set_parent_color(parent, node, RB_RED);
                    if let Some(f) = augment_rotate {
                        f(parent, node);
                    }
                    parent = node;
                    tmp = (*node).rb_left;
                }

                rb_write_right(gparent, tmp);
                rb_write_left(parent, gparent);
                if !tmp.is_null() {
                    rb_set_parent_color(tmp, gparent, RB_BLACK);
                }
                rb_rotate_set_parents(gparent, parent, root, RB_RED);
                if let Some(f) = augment_rotate {
                    f(gparent, parent);
                }
                break;
            }
        }
    }
}

unsafe fn rb_erase_color_internal(
    parent: *mut RbNode,
    root: *mut RbRoot,
    augment_rotate: Option<AugmentRotate>,
) {
    unsafe {
        let mut parent = parent;
        let mut node: *mut RbNode = null_mut();

        loop {
            let mut sibling = (*parent).rb_right;

            if node != sibling {
                /* node == parent->rb_left */
                if rb_is_red(sibling) {
                    let tmp1 = (*sibling).rb_left;
                    rb_write_right(parent, tmp1);
                    rb_write_left(sibling, parent);
                    if !tmp1.is_null() {
                        rb_set_parent_color(tmp1, parent, RB_BLACK);
                    }
                    rb_rotate_set_parents(parent, sibling, root, RB_RED);
                    if let Some(f) = augment_rotate {
                        f(parent, sibling);
                    }
                    sibling = tmp1;
                }

                let mut tmp1 = (*sibling).rb_right;
                if tmp1.is_null() || rb_is_black(tmp1) {
                    let tmp2 = (*sibling).rb_left;
                    if tmp2.is_null() || rb_is_black(tmp2) {
                        rb_set_parent_color(sibling, parent, RB_RED);
                        if rb_is_red(parent) {
                            rb_set_black(parent);
                        } else {
                            node = parent;
                            parent = rb_parent(node);
                            if !parent.is_null() {
                                continue;
                            }
                        }
                        break;
                    }

                    let tmp1b = (*tmp2).rb_right;
                    rb_write_left(sibling, tmp1b);
                    rb_write_right(tmp2, sibling);
                    rb_write_right(parent, tmp2);
                    if !tmp1b.is_null() {
                        rb_set_parent_color(tmp1b, sibling, RB_BLACK);
                    }
                    if let Some(f) = augment_rotate {
                        f(sibling, tmp2);
                    }
                    tmp1 = sibling;
                    sibling = tmp2;
                    let _ = tmp1;
                }

                let tmp2 = (*sibling).rb_left;
                rb_write_right(parent, tmp2);
                rb_write_left(sibling, parent);
                rb_set_parent_color(tmp1, sibling, RB_BLACK);
                if !tmp2.is_null() {
                    rb_set_parent(tmp2, parent);
                }
                rb_rotate_set_parents(parent, sibling, root, RB_BLACK);
                if let Some(f) = augment_rotate {
                    f(parent, sibling);
                }
                break;
            } else {
                /* node == parent->rb_right */
                sibling = (*parent).rb_left;
                if rb_is_red(sibling) {
                    let tmp1 = (*sibling).rb_right;
                    rb_write_left(parent, tmp1);
                    rb_write_right(sibling, parent);
                    if !tmp1.is_null() {
                        rb_set_parent_color(tmp1, parent, RB_BLACK);
                    }
                    rb_rotate_set_parents(parent, sibling, root, RB_RED);
                    if let Some(f) = augment_rotate {
                        f(parent, sibling);
                    }
                    sibling = tmp1;
                }

                let mut tmp1 = (*sibling).rb_left;
                if tmp1.is_null() || rb_is_black(tmp1) {
                    let tmp2 = (*sibling).rb_right;
                    if tmp2.is_null() || rb_is_black(tmp2) {
                        rb_set_parent_color(sibling, parent, RB_RED);
                        if rb_is_red(parent) {
                            rb_set_black(parent);
                        } else {
                            node = parent;
                            parent = rb_parent(node);
                            if !parent.is_null() {
                                continue;
                            }
                        }
                        break;
                    }

                    let tmp1b = (*tmp2).rb_left;
                    rb_write_right(sibling, tmp1b);
                    rb_write_left(tmp2, sibling);
                    rb_write_left(parent, tmp2);
                    if !tmp1b.is_null() {
                        rb_set_parent_color(tmp1b, sibling, RB_BLACK);
                    }
                    if let Some(f) = augment_rotate {
                        f(sibling, tmp2);
                    }
                    tmp1 = sibling;
                    sibling = tmp2;
                    let _ = tmp1;
                }

                let tmp2 = (*sibling).rb_right;
                rb_write_left(parent, tmp2);
                rb_write_right(sibling, parent);
                rb_set_parent_color(tmp1, sibling, RB_BLACK);
                if !tmp2.is_null() {
                    rb_set_parent(tmp2, parent);
                }
                rb_rotate_set_parents(parent, sibling, root, RB_BLACK);
                if let Some(f) = augment_rotate {
                    f(parent, sibling);
                }
                break;
            }
        }
    }
}

unsafe fn rb_erase_internal(node: *mut RbNode, root: *mut RbRoot) -> *mut RbNode {
    unsafe {
        let child = (*node).rb_right;
        let mut tmp = (*node).rb_left;
        let mut parent: *mut RbNode;
        let rebalance: *mut RbNode;
        let pc: usize;

        if tmp.is_null() {
            pc = (*node).__rb_parent_color as usize;
            parent = rb_parent_from_pc(pc);
            rb_change_child(node, child, parent, root);
            if !child.is_null() {
                (*child).__rb_parent_color = pc as _;
                rebalance = null_mut();
            } else {
                rebalance = if pc_is_black(pc) { parent } else { null_mut() };
            }
        } else if child.is_null() {
            pc = (*node).__rb_parent_color as usize;
            (*tmp).__rb_parent_color = pc as _;
            parent = rb_parent_from_pc(pc);
            rb_change_child(node, tmp, parent, root);
            rebalance = null_mut();
        } else {
            let mut successor = child;
            let child2: *mut RbNode;

            tmp = (*child).rb_left;
            if tmp.is_null() {
                parent = successor;
                child2 = (*successor).rb_right;
            } else {
                loop {
                    parent = successor;
                    successor = tmp;
                    tmp = (*tmp).rb_left;
                    if tmp.is_null() {
                        break;
                    }
                }
                child2 = (*successor).rb_right;
                rb_write_left(parent, child2);
                rb_write_right(successor, child);
                rb_set_parent(child, successor);
            }

            tmp = (*node).rb_left;
            rb_write_left(successor, tmp);
            rb_set_parent(tmp, successor);

            pc = (*node).__rb_parent_color as usize;
            tmp = rb_parent_from_pc(pc);
            rb_change_child(node, successor, tmp, root);

            if !child2.is_null() {
                rb_set_parent_color(child2, parent, RB_BLACK);
                rebalance = null_mut();
            } else {
                rebalance = if rb_is_black(successor) {
                    parent
                } else {
                    null_mut()
                };
            }
            (*successor).__rb_parent_color = pc as _;
            tmp = successor;
        }

        let _ = tmp;
        rebalance
    }
}

/// Rebalance after deleting one black node (`lib/rbtree.c:__rb_erase_color`).
#[no_mangle]
pub extern "C" fn __rb_erase_color(
    parent: *mut RbNode,
    root: *mut RbRoot,
    augment_rotate: Option<AugmentRotate>,
) {
    unsafe {
        rb_erase_color_internal(parent, root, augment_rotate);
    }
}

/// Insert and rebalance a newly linked red node (`lib/rbtree.c:rb_insert_color`).
#[no_mangle]
pub extern "C" fn rb_insert_color(node: *mut RbNode, root: *mut RbRoot) {
    unsafe {
        rb_insert_internal(node, root, None);
    }
}

/// Erase a node (`lib/rbtree.c:rb_erase`).
#[no_mangle]
pub extern "C" fn rb_erase(node: *mut RbNode, root: *mut RbRoot) {
    unsafe {
        let rebalance = rb_erase_internal(node, root);
        if !rebalance.is_null() {
            rb_erase_color_internal(rebalance, root, None);
        }
    }
}

/// Erase a node from a linked tree (`lib/rbtree.c:rb_erase_linked`).
#[no_mangle]
pub extern "C" fn rb_erase_linked(
    node: *mut bindings::rb_node_linked,
    root: *mut bindings::rb_root_linked,
) -> bool {
    unsafe {
        let prev = (*node).prev;
        let next = (*node).next;

        if !prev.is_null() {
            (*prev).next = next;
        } else {
            (*root).rb_leftmost = next;
        }

        if !next.is_null() {
            (*next).prev = prev;
        }

        rb_erase(
            addr_of_mut!((*node).node),
            addr_of_mut!((*root).rb_root),
        );

        let node_rb = addr_of_mut!((*node).node);
        (*node_rb).__rb_parent_color = node_rb as usize as _;
        (*node).prev = null_mut();
        (*node).next = null_mut();

        !(*root).rb_leftmost.is_null()
    }
}

/// Augmented rbtree insertion (`lib/rbtree.c:__rb_insert_augmented`).
#[no_mangle]
pub extern "C" fn __rb_insert_augmented(
    node: *mut RbNode,
    root: *mut RbRoot,
    augment_rotate: Option<AugmentRotate>,
) {
    unsafe {
        rb_insert_internal(node, root, augment_rotate);
    }
}

#[inline]
unsafe fn rb_is_empty_node(node: *mut RbNode) -> bool {
    unsafe { (*node).__rb_parent_color as usize == node as usize }
}

/// Next node in sort order (`lib/rbtree.c:rb_next`).
#[no_mangle]
pub extern "C" fn rb_next(node: *const RbNode) -> *mut RbNode {
    unsafe {
        let mut node = node as *mut RbNode;
        if node.is_null() || rb_is_empty_node(node) {
            return null_mut();
        }

        if !(*node).rb_right.is_null() {
            node = (*node).rb_right;
            while !(*node).rb_left.is_null() {
                node = (*node).rb_left;
            }
            return node;
        }

        loop {
            let parent = rb_parent(node);
            if parent.is_null() || node != (*parent).rb_right {
                return parent;
            }
            node = parent;
        }
    }
}

/// Previous node in sort order (`lib/rbtree.c:rb_prev`).
#[no_mangle]
pub extern "C" fn rb_prev(node: *const RbNode) -> *mut RbNode {
    unsafe {
        let mut node = node as *mut RbNode;
        if node.is_null() || rb_is_empty_node(node) {
            return null_mut();
        }

        if !(*node).rb_left.is_null() {
            node = (*node).rb_left;
            while !(*node).rb_right.is_null() {
                node = (*node).rb_right;
            }
            return node;
        }

        loop {
            let parent = rb_parent(node);
            if parent.is_null() || node != (*parent).rb_left {
                return parent;
            }
            node = parent;
        }
    }
}

/// Replace one node with another (`lib/rbtree.c:rb_replace_node`).
#[no_mangle]
pub extern "C" fn rb_replace_node(
    victim: *mut RbNode,
    new: *mut RbNode,
    root: *mut RbRoot,
) {
    unsafe {
        let parent = rb_parent(victim);
        core::ptr::copy(victim, new, 1);

        if !(*victim).rb_left.is_null() {
            rb_set_parent((*victim).rb_left, new);
        }
        if !(*victim).rb_right.is_null() {
            rb_set_parent((*victim).rb_right, new);
        }
        rb_change_child(victim, new, parent, root);
    }
}

/// RCU-safe variant of `rb_replace_node`.
#[no_mangle]
pub extern "C" fn rb_replace_node_rcu(
    victim: *mut RbNode,
    new: *mut RbNode,
    root: *mut RbRoot,
) {
    unsafe {
        let parent = rb_parent(victim);
        core::ptr::copy(victim, new, 1);

        if !(*victim).rb_left.is_null() {
            rb_set_parent((*victim).rb_left, new);
        }
        if !(*victim).rb_right.is_null() {
            rb_set_parent((*victim).rb_right, new);
        }
        rb_change_child_rcu(victim, new, parent, root);
    }
}

unsafe fn rb_left_deepest_node(node: *mut RbNode) -> *mut RbNode {
    unsafe {
        let mut node = node;
        loop {
            if !(*node).rb_left.is_null() {
                node = (*node).rb_left;
            } else if !(*node).rb_right.is_null() {
                node = (*node).rb_right;
            } else {
                return node;
            }
        }
    }
}

/// Next node in postorder (`lib/rbtree.c:rb_next_postorder`).
#[no_mangle]
pub extern "C" fn rb_next_postorder(node: *const RbNode) -> *mut RbNode {
    unsafe {
        if node.is_null() {
            return null_mut();
        }
        let node = node as *mut RbNode;
        let parent = rb_parent(node);
        if !parent.is_null() && node == (*parent).rb_left && !(*parent).rb_right.is_null() {
            rb_left_deepest_node((*parent).rb_right)
        } else {
            parent
        }
    }
}

/// First node in postorder (`lib/rbtree.c:rb_first_postorder`).
#[no_mangle]
pub extern "C" fn rb_first_postorder(root: *const RbRoot) -> *mut RbNode {
    unsafe {
        if root.is_null() || (*root).rb_node.is_null() {
            return null_mut();
        }
        rb_left_deepest_node((*root).rb_node)
    }
}

#[kunit_tests(ferrix_rbtree)]
mod tests {
    use super::*;
    use kernel::prelude::*;

    const N: usize = 512;

    unsafe fn node_index(node: *mut RbNode, base: *mut RbNode, stride: usize) -> usize {
        (node as usize - base as usize) / stride
    }

    unsafe fn insert_node(
        root: *mut RbRoot,
        base: *mut RbNode,
        stride: usize,
        node: *mut RbNode,
    ) {
        unsafe {
            let key = node_index(node, base, stride);
            let mut link: *mut *mut RbNode = core::ptr::addr_of_mut!((*root).rb_node);
            let mut parent: *mut RbNode = null_mut();

            while !(*link).is_null() {
                parent = *link;
                let pkey = node_index(parent, base, stride);
                if key < pkey {
                    link = core::ptr::addr_of_mut!((*parent).rb_left);
                } else {
                    link = core::ptr::addr_of_mut!((*parent).rb_right);
                }
            }

            (*node).__rb_parent_color = parent as usize as _;
            (*node).rb_left = null_mut();
            (*node).rb_right = null_mut();
            *link = node;
            rb_insert_color(node, root);
        }
    }

    unsafe fn verify_subtree(
        node: *mut RbNode,
        parent: *mut RbNode,
        base: *mut RbNode,
        stride: usize,
        active: &[bool],
        last_key: &mut i64,
    ) -> Option<(i32, usize)> {
        unsafe {
            if node.is_null() {
                return Some((0, 0));
            }

            let idx = node_index(node, base, stride);
            if idx >= active.len() || !active[idx] {
                return None;
            }

            let pc = (*node).__rb_parent_color as usize;
            if (pc & !3usize) != parent as usize {
                return None;
            }
            let color = pc & 1;

            let left = verify_subtree(
                (*node).rb_left,
                node,
                base,
                stride,
                active,
                last_key,
            )?;

            if idx as i64 <= *last_key {
                return None;
            }
            *last_key = idx as i64;

            if color == RB_RED {
                if !(*node).rb_left.is_null() && rb_is_red((*node).rb_left) {
                    return None;
                }
                if !(*node).rb_right.is_null() && rb_is_red((*node).rb_right) {
                    return None;
                }
            }

            let right = verify_subtree(
                (*node).rb_right,
                node,
                base,
                stride,
                active,
                last_key,
            )?;

            if left.0 != right.0 {
                return None;
            }
            let bh = left.0 + if color == RB_BLACK { 1 } else { 0 };
            Some((bh, left.1 + right.1 + 1))
        }
    }

    unsafe fn verify_tree(
        root: *mut RbRoot,
        base: *mut RbNode,
        stride: usize,
        active: &[bool],
        expected: usize,
    ) -> bool {
        unsafe {
            let root_node = (*root).rb_node;
            if root_node.is_null() {
                return expected == 0;
            }
            if !rb_is_black(root_node) {
                return false;
            }

            let mut last_key = -1i64;
            match verify_subtree(
                root_node,
                null_mut(),
                base,
                stride,
                active,
                &mut last_key,
            ) {
                Some((_, count)) => count == expected,
                None => false,
            }
        }
    }

    fn alloc_nodes(count: usize) -> Option<KVec<RbNode>> {
        let mut nodes = match KVec::<RbNode>::with_capacity(count, GFP_KERNEL) {
            Ok(v) => v,
            Err(_) => return None,
        };
        for _ in 0..count {
            // SAFETY: A zeroed rb_node is a valid empty node (no parent/children).
            if nodes.push(unsafe { core::mem::zeroed() }, GFP_KERNEL).is_err() {
                return None;
            }
        }
        Some(nodes)
    }

    #[test]
    fn rbtree_insert_walk_and_postorder() {
        let n = 128usize;
        let mut nodes = match alloc_nodes(n) {
            Some(v) => v,
            None => {
                assert!(false);
                return;
            }
        };
        let base = nodes.as_mut_ptr();
        let stride = core::mem::size_of::<RbNode>();
        let mut root: RbRoot = unsafe { core::mem::zeroed() };
        let mut active = [false; 128];

        for key in 0..n {
            active[key] = true;
            unsafe {
                insert_node(&mut root, base, stride, base.add(key));
            }
        }

        assert!(unsafe { verify_tree(&mut root, base, stride, &active[..], n) });

        // Forward traversal via rb_next.
        let mut node = unsafe { (*root.rb_node).rb_left };
        while !unsafe { (*node).rb_left }.is_null() {
            node = unsafe { (*node).rb_left };
        }
        let mut expected_key = 0usize;
        while !node.is_null() {
            assert_eq!(
                unsafe { node_index(node, base, stride) },
                expected_key
            );
            expected_key += 1;
            node = rb_next(node);
        }
        assert_eq!(expected_key, n);

        // Reverse traversal via rb_prev.
        let mut node = unsafe { (*root.rb_node).rb_right };
        while !unsafe { (*node).rb_right }.is_null() {
            node = unsafe { (*node).rb_right };
        }
        let mut expected_key = n;
        while !node.is_null() {
            expected_key -= 1;
            assert_eq!(
                unsafe { node_index(node, base, stride) },
                expected_key
            );
            node = rb_prev(node);
        }
        assert_eq!(expected_key, 0);

        // Postorder should visit every node exactly once.
        let mut seen = [false; 128];
        let mut node = rb_first_postorder(&root);
        let mut seen_count = 0usize;
        while !node.is_null() {
            let idx = unsafe { node_index(node, base, stride) };
            assert!(!seen[idx]);
            seen[idx] = true;
            seen_count += 1;
            node = rb_next_postorder(node);
        }
        assert_eq!(seen_count, n);
    }

    #[test]
    fn rbtree_random_insert_delete_stress() {
        let mut nodes = match alloc_nodes(N) {
            Some(v) => v,
            None => {
                assert!(false);
                return;
            }
        };
        let base = nodes.as_mut_ptr();
        let stride = core::mem::size_of::<RbNode>();
        let mut root: RbRoot = unsafe { core::mem::zeroed() };
        let mut active = [false; N];
        let mut order = [0usize; N];

        for (i, slot) in order.iter_mut().enumerate() {
            *slot = i;
        }
        let mut state = 0x1234_5678u32;
        for i in (1..N).rev() {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let j = (state as usize) % (i + 1);
            order.swap(i, j);
        }

        for (step, &key) in order.iter().enumerate() {
            active[key] = true;
            unsafe {
                insert_node(&mut root, base, stride, base.add(key));
            }
            if step % 8 == 7 || step + 1 == N {
                assert!(unsafe {
                    verify_tree(&mut root, base, stride, &active[..], step + 1)
                });
            }
        }

        // Verify in-order order after all insertions.
        let mut node = unsafe { (*root.rb_node).rb_left };
        while !unsafe { (*node).rb_left }.is_null() {
            node = unsafe { (*node).rb_left };
        }
        for expected in 0..N {
            assert_eq!(unsafe { node_index(node, base, stride) }, expected);
            node = rb_next(node);
        }
        assert!(node.is_null());

        let mut remaining = N;
        for (step, &key) in order.iter().enumerate() {
            unsafe {
                rb_erase(base.add(key), &mut root);
            }
            active[key] = false;
            remaining -= 1;
            if step % 8 == 7 || remaining == 0 {
                assert!(unsafe {
                    verify_tree(&mut root, base, stride, &active[..], remaining)
                });
            }
        }
        assert!(root.rb_node.is_null());
    }

    #[test]
    fn rbtree_replace_and_linked() {
        let mut nodes = match alloc_nodes(4) {
            Some(v) => v,
            None => {
                assert!(false);
                return;
            }
        };
        let base = nodes.as_mut_ptr();
        let stride = core::mem::size_of::<RbNode>();
        let mut root: RbRoot = unsafe { core::mem::zeroed() };

        for key in 0..4usize {
            unsafe {
                insert_node(&mut root, base, stride, base.add(key));
            }
        }

        let node0 = unsafe { base.add(0) };
        let node1 = unsafe { base.add(1) };
        let node2 = unsafe { base.add(2) };
        let mut spare: RbNode = unsafe { core::mem::zeroed() };

        rb_replace_node(node1, &mut spare, &mut root);
        assert_eq!(rb_prev(&spare), node0);
        assert_eq!(rb_next(&spare), node2);
        assert_eq!(rb_next(node0), &mut spare);
        assert_eq!(rb_prev(node2), &mut spare);

        rb_erase(&mut spare, &mut root);
        assert_eq!(rb_next(node0), node2);

        // Linked tree erase updates prev/next and leftmost pointer.
        let mut linked: [bindings::rb_node_linked; 3] = unsafe { core::mem::zeroed() };
        let lbase = core::ptr::addr_of_mut!(linked[0].node);
        let lstride = core::mem::size_of::<bindings::rb_node_linked>();
        let mut lroot: bindings::rb_root_linked = unsafe { core::mem::zeroed() };

        for i in 0..3usize {
            unsafe {
                let node = core::ptr::addr_of_mut!(linked[i].node);
                insert_node(
                    &mut lroot.rb_root,
                    lbase,
                    lstride,
                    node,
                );
            }
        }
        linked[0].prev = null_mut();
        linked[0].next = core::ptr::addr_of_mut!(linked[1]);
        linked[1].prev = core::ptr::addr_of_mut!(linked[0]);
        linked[1].next = core::ptr::addr_of_mut!(linked[2]);
        linked[2].prev = core::ptr::addr_of_mut!(linked[1]);
        linked[2].next = null_mut();
        lroot.rb_leftmost = core::ptr::addr_of_mut!(linked[0]);

        assert!(rb_erase_linked(
            core::ptr::addr_of_mut!(linked[1]),
            &mut lroot,
        ));
        assert_eq!(lroot.rb_leftmost, core::ptr::addr_of_mut!(linked[0]));
        assert_eq!(linked[0].next, core::ptr::addr_of_mut!(linked[2]));
        assert_eq!(linked[2].prev, core::ptr::addr_of_mut!(linked[0]));
        assert!(linked[1].prev.is_null() && linked[1].next.is_null());

        assert!(rb_erase_linked(
            core::ptr::addr_of_mut!(linked[0]),
            &mut lroot,
        ));
        assert_eq!(lroot.rb_leftmost, core::ptr::addr_of_mut!(linked[2]));
        assert!(!rb_erase_linked(
            core::ptr::addr_of_mut!(linked[2]),
            &mut lroot,
        ));
        assert!(lroot.rb_leftmost.is_null());
    }
}
