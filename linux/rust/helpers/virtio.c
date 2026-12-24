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

__rust_helper int
rust_helper_virtio_find_two_vqs(struct virtio_device *vdev,
				struct virtqueue **vq0, struct virtqueue **vq1,
				const char *name0, const char *name1,
				vq_callback_t *cb0, vq_callback_t *cb1)
{
	struct virtqueue *vqs[2];
	struct virtqueue_info info[2] = {
		{ .name = name0, .callback = cb0, .ctx = false },
		{ .name = name1, .callback = cb1, .ctx = false },
	};
	int ret = virtio_find_vqs(vdev, 2, vqs, info, NULL);

	if (ret)
		return ret;
	*vq0 = vqs[0];
	*vq1 = vqs[1];
	return 0;
}

__rust_helper void
rust_helper_virtio_config_get(struct virtio_device *vdev, unsigned int offset,
			      void *buf, unsigned int len)
{
	vdev->config->get(vdev, offset, buf, len);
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

__rust_helper void *
rust_helper_virtio_get_drvdata(struct virtqueue *vq)
{
	return dev_get_drvdata(&vq->vdev->dev);
}
