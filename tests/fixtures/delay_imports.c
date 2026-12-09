#include <Windows.h>

int main(void)
{
    return GetCurrentProcessId() != 0 &&
           GetSystemMetrics(SM_CXSCREEN) > 0 ? 0 : 1;
}
