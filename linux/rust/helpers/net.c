// SPDX-License-Identifier: GPL-2.0

#include <linux/etherdevice.h>
#include <linux/netdevice.h>
#include <linux/skbuff.h>
#include <linux/virtio.h>

__rust_helper struct net_device *rust_helper_netdev_alloc_etherdev(int sizeof_priv)
{
	return alloc_etherdev(sizeof_priv);
}

__rust_helper int rust_helper_netdev_register(struct net_device *dev)
{
	return register_netdev(dev);
}

__rust_helper void rust_helper_netdev_unregister(struct net_device *dev)
{
	unregister_netdev(dev);
}

__rust_helper void rust_helper_netdev_free(struct net_device *dev)
{
	free_netdev(dev);
}

__rust_helper void rust_helper_netdev_set_ops(struct net_device *dev,
					      const struct net_device_ops *ops)
{
	dev->netdev_ops = ops;
}

__rust_helper void rust_helper_netdev_set_mac(struct net_device *dev,
					      const unsigned char *addr)
{
	eth_hw_addr_set(dev, addr);
}

__rust_helper void rust_helper_netdev_priv_set(struct net_device *dev, void *ptr)
{
	*(void **)netdev_priv(dev) = ptr;
}

__rust_helper void *rust_helper_netdev_priv_get(struct net_device *dev)
{
	return *(void **)netdev_priv(dev);
}

__rust_helper void rust_helper_netdev_start_queue(struct net_device *dev)
{
	netif_start_queue(dev);
}

__rust_helper void rust_helper_netdev_stop_queue(struct net_device *dev)
{
	netif_stop_queue(dev);
}

__rust_helper void rust_helper_netdev_wake_queue(struct net_device *dev)
{
	netif_wake_queue(dev);
}

__rust_helper void rust_helper_netdev_carrier_on(struct net_device *dev)
{
	netif_carrier_on(dev);
}

__rust_helper void rust_helper_netdev_carrier_off(struct net_device *dev)
{
	netif_carrier_off(dev);
}

__rust_helper unsigned int rust_helper_skb_len(const struct sk_buff *skb)
{
	return skb->len;
}

__rust_helper int rust_helper_skb_copy_data(const struct sk_buff *skb,
					    void *dst, unsigned int len)
{
	if (skb->len > len)
		return -EMSGSIZE;
	return skb_copy_bits(skb, 0, dst, skb->len);
}

__rust_helper void rust_helper_skb_free(struct sk_buff *skb)
{
	dev_kfree_skb_any(skb);
}

__rust_helper void rust_helper_netdev_tx_stats(struct net_device *dev,
					       unsigned int len)
{
	dev->stats.tx_packets++;
	dev->stats.tx_bytes += len;
}

__rust_helper struct napi_struct *rust_helper_napi_alloc(void)
{
	return kzalloc(sizeof(struct napi_struct), GFP_KERNEL);
}

__rust_helper void rust_helper_napi_free(struct napi_struct *napi)
{
	kfree(napi);
}

__rust_helper void rust_helper_netdev_napi_add(struct net_device *dev,
					       struct napi_struct *napi,
					       int (*poll)(struct napi_struct *, int))
{
	netif_napi_add(dev, napi, poll);
}

__rust_helper void rust_helper_netdev_napi_del(struct napi_struct *napi)
{
	netif_napi_del(napi);
}

__rust_helper void rust_helper_napi_enable(struct napi_struct *napi)
{
	napi_enable(napi);
}

__rust_helper void rust_helper_napi_disable(struct napi_struct *napi)
{
	napi_disable(napi);
}

__rust_helper struct net_device *rust_helper_napi_get_dev(const struct napi_struct *napi)
{
	return napi->dev;
}

__rust_helper void rust_helper_netdev_napi_schedule(struct napi_struct *napi,
						    struct virtqueue *vq)
{
	if (napi_schedule_prep(napi)) {
		virtqueue_disable_cb(vq);
		__napi_schedule(napi);
	}
}

__rust_helper bool rust_helper_netdev_napi_complete(struct napi_struct *napi,
						    struct virtqueue *vq,
						    int processed)
{
	unsigned int opaque = virtqueue_enable_cb_prepare(vq);

	if (napi_complete_done(napi, processed)) {
		if (unlikely(virtqueue_poll(vq, opaque))) {
			if (napi_schedule_prep(napi)) {
				virtqueue_disable_cb(vq);
				__napi_schedule(napi);
			}
		}
		return true;
	}

	virtqueue_disable_cb(vq);
	return false;
}

__rust_helper int rust_helper_netdev_napi_rx_frame(struct napi_struct *napi,
						   struct net_device *dev,
						   const unsigned char *data,
						   unsigned int len)
{
	struct sk_buff *skb;

	skb = netdev_alloc_skb_ip_align(dev, len);
	if (!skb) {
		dev->stats.rx_dropped++;
		return 0;
	}

	skb_put_data(skb, data, len);
	skb->protocol = eth_type_trans(skb, dev);
	dev->stats.rx_packets++;
	dev->stats.rx_bytes += len;
	napi_gro_receive(napi, skb);
	return 1;
}
