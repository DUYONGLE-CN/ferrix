// SPDX-License-Identifier: GPL-2.0
/*
 * C helpers for the Rust virtio virtqueue abstraction.
 */

#include <linux/virtio.h>
#include <linux/virtio_config.h>
#include <linux/virtio_ring.h>

__rust_helper int
rust_helper_virtio_find_one_vq(struct virtio_device *vdev, struct virtqueue **vq,
			       const char *name, vq_callback_t *callback)
{
	struct virtqueue_info info = {
		.name = name,
		.callback = callback,
		.ctx = false,
	};

	return virtio_find_vqs(vdev, 1, vq, &info, NULL);
}

__rust_helper void
rust_helper_virtio_del_vqs(struct virtio_device *vdev)
{
	if (vdev->config->del_vqs)
		vdev->config->del_vqs(vdev);
}

__rust_helper void
rust_helper_virtio_device_ready(struct virtio_device *vdev)
{
	virtio_device_ready(vdev);
}

__rust_helper bool
rust_helper_virtio_has_feature(const struct virtio_device *vdev, unsigned int fbit)
{
	return virtio_has_feature(vdev, fbit);
}
