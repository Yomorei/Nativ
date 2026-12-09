RWByteAddressBuffer output : register(u0);

[RootSignature("UAV(u0)")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    uint a = 0xffffff00u + id.x;
    uint b = id.x * 3u + 7u;

    output.Store(id.x * 4u, nativ_rdna(a, b));
}
