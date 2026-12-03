[RootSignature("RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT)")]
float4 vs_main(uint id : SV_VertexID) : SV_Position
{
    float2 position = float2(
        id == 2 ? 3.0 : -1.0,
        id == 1 ? 3.0 : -1.0
    );

    return float4(position, 0.0, 1.0);
}

float4 ps_main() : SV_Target0
{
    return float4(0.0, 1.0, 0.0, 1.0);
}
