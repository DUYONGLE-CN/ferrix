// SPDX-License-Identifier: GPL-2.0

#include <linux/rbtree.h>

__rust_helper void rust_helper_rb_link_node(struct rb_node *node,
					    struct rb_node *parent,
					    struct rb_node **rb_link)
{
	rb_link_node(node, parent, rb_link);
}

__rust_helper struct rb_node *rust_helper_rb_first(const struct rb_root *root)
{
	return rb_first(root);
}

__rust_helper struct rb_node *rust_helper_rb_last(const struct rb_root *root)
{
	return rb_last(root);
}

__rust_helper void rust_helper_rb_write_left(struct rb_node *node,
					     struct rb_node *val)
{
	WRITE_ONCE(node->rb_left, val);
}

__rust_helper void rust_helper_rb_write_right(struct rb_node *node,
					      struct rb_node *val)
{
	WRITE_ONCE(node->rb_right, val);
}

__rust_helper void rust_helper_rb_write_root(struct rb_root *root,
					     struct rb_node *val)
{
	WRITE_ONCE(root->rb_node, val);
}

__rust_helper void rust_helper_rb_write_left_rcu(struct rb_node *node,
						 struct rb_node *val)
{
	rcu_assign_pointer(node->rb_left, val);
}

__rust_helper void rust_helper_rb_write_right_rcu(struct rb_node *node,
						  struct rb_node *val)
{
	rcu_assign_pointer(node->rb_right, val);
}

__rust_helper void rust_helper_rb_write_root_rcu(struct rb_root *root,
						 struct rb_node *val)
{
	rcu_assign_pointer(root->rb_node, val);
}
