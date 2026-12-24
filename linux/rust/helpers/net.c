// SPDX-License-Identifier: GPL-2.0

#include <linux/etherdevice.h>
#include <linux/netdevice.h>
#include <linux/skbuff.h>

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

__rust_helper int rust_helper_netdev_rx_frame(struct net_device *dev,
					      const unsigned char *data,
					      unsigned int len)
{
	struct sk_buff *skb;

	skb = netdev_alloc_skb_ip_align(dev, len);
	if (!skb) {
		dev->stats.rx_dropped++;
		return -ENOMEM;
	}

	skb_put_data(skb, data, len);
	skb->protocol = eth_type_trans(skb, dev);
	dev->stats.rx_packets++;
	dev->stats.rx_bytes += len;
	return netif_rx(skb);
}
