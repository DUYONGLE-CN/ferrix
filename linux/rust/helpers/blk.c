// SPDX-License-Identifier: GPL-2.0

#include <linux/blk-mq.h>
#include <linux/blkdev.h>

__rust_helper void *rust_helper_blk_mq_rq_to_pdu(struct request *rq)
{
	return blk_mq_rq_to_pdu(rq);
}

__rust_helper struct request *rust_helper_blk_mq_rq_from_pdu(void *pdu)
{
	return blk_mq_rq_from_pdu(pdu);
}

__rust_helper unsigned int rust_helper_blk_rq_op(struct request *rq)
{
	return req_op(rq);
}

__rust_helper sector_t rust_helper_blk_rq_sector(struct request *rq)
{
	return blk_rq_pos(rq);
}

__rust_helper unsigned int rust_helper_blk_rq_bytes(struct request *rq)
{
	return blk_rq_bytes(rq);
}

__rust_helper unsigned int rust_helper_blk_rq_nr_phys_segments(struct request *rq)
{
	return blk_rq_nr_phys_segments(rq);
}

__rust_helper unsigned int rust_helper_blk_rq_map_sg(struct request *rq,
						      struct scatterlist *sglist)
{
	return blk_rq_map_sg(rq, sglist);
}
