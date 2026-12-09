RWByteAddressBuffer output : register(u0);

[RootSignature("UAV(u0)")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    float a = (float)id.x * 0.25f + 1.0f;
    float b = 1.5f;

    output.Store(
        id.x * 4u,
        nativ_rdna(asuint(a), asuint(b))
    );
}