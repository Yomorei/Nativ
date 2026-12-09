s_mov_b32 s0, 0x12345678
s_cmp_eq_u32 s0, 0x12345678
s_cbranch_scc0 .Lwrong
v_mov_b32_e32 v2, v0
s_cbranch_scc1 .Lnext
.Lwrong:
v_mov_b32_e32 v2, 0
.Lnext:
s_cmp_eq_u32 s0, 8
s_cbranch_scc1 .Lend
v_add_nc_u32_e32 v2, v2, v1
s_cbranch_scc0 .Lend
v_mov_b32_e32 v2, 1
.Lend:
s_endpgm