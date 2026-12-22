#ifdef _WIN32
#define DIRECTINPUT_VERSION 0x0800
#define INITGUID
#include <windows.h>
#include <dinput.h>

struct WheelForce {
    IDirectInput8W *input = nullptr;
    IDirectInputDevice8W *device = nullptr;
    IDirectInputEffect *effect = nullptr;
};

static BOOL CALLBACK found(const DIDEVICEINSTANCEW *seen, void *context) {
    auto *force = static_cast<WheelForce *>(context);
    if (GET_DIDEVICE_TYPE(seen->dwDevType) != DI8DEVTYPE_DRIVING) {
        return DIENUM_CONTINUE;
    }
    return SUCCEEDED(force->input->CreateDevice(seen->guidInstance, &force->device, nullptr)) ? DIENUM_STOP : DIENUM_CONTINUE;
}

extern "C" void apex_force_close(WheelForce *force) {
    if (!force) {
        return;
    }
    if (force->effect) {
        force->effect->Stop();
        force->effect->Release();
    }
    if (force->device) {
        force->device->Unacquire();
        force->device->Release();
    }
    if (force->input) {
        force->input->Release();
    }
    delete force;
}

static bool prepare(WheelForce *force, HWND window) {
    auto instance = GetModuleHandleW(nullptr);
    if (FAILED(DirectInput8Create(instance, DIRECTINPUT_VERSION, IID_IDirectInput8W, reinterpret_cast<void **>(&force->input), nullptr))) {
        return false;
    }
    force->input->EnumDevices(DI8DEVCLASS_GAMECTRL, found, force, DIEDFL_ATTACHEDONLY | DIEDFL_FORCEFEEDBACK);
    auto *device = force->device;
    if (!device || FAILED(device->SetDataFormat(&c_dfDIJoystick2)) || FAILED(device->SetCooperativeLevel(window, DISCL_EXCLUSIVE | DISCL_BACKGROUND))) {
        return false;
    }
    DIPROPDWORD centre = {};
    centre.diph.dwSize = sizeof(centre);
    centre.diph.dwHeaderSize = sizeof(DIPROPHEADER);
    centre.diph.dwHow = DIPH_DEVICE;
    centre.dwData = DIPROPAUTOCENTER_OFF;
    device->SetProperty(DIPROP_AUTOCENTER, &centre.diph);
    if (FAILED(device->Acquire())) {
        return false;
    }
    DWORD axis = DIJOFS_X;
    LONG direction = 0;
    DICONSTANTFORCE strength = {0};
    DIEFFECT made = {};
    made.dwSize = sizeof(made);
    made.dwFlags = DIEFF_CARTESIAN | DIEFF_OBJECTOFFSETS;
    made.dwDuration = INFINITE;
    made.dwGain = DI_FFNOMINALMAX;
    made.dwTriggerButton = DIEB_NOTRIGGER;
    made.cAxes = 1;
    made.rgdwAxes = &axis;
    made.rglDirection = &direction;
    made.cbTypeSpecificParams = sizeof(strength);
    made.lpvTypeSpecificParams = &strength;
    return SUCCEEDED(device->CreateEffect(GUID_ConstantForce, &made, &force->effect, nullptr)) && SUCCEEDED(force->effect->Start(1, 0));
}

extern "C" WheelForce *apex_force_open(void *window) {
    auto *force = new WheelForce;
    if (prepare(force, static_cast<HWND>(window))) {
        return force;
    }
    apex_force_close(force);
    return nullptr;
}

extern "C" bool apex_force_push(WheelForce *force, float turn) {
    DICONSTANTFORCE strength = {static_cast<LONG>(turn * DI_FFNOMINALMAX)};
    DIEFFECT made = {};
    made.dwSize = sizeof(made);
    made.cbTypeSpecificParams = sizeof(strength);
    made.lpvTypeSpecificParams = &strength;
    HRESULT result = force->effect->SetParameters(&made, DIEP_TYPESPECIFICPARAMS);
    if (result == static_cast<HRESULT>(DIERR_INPUTLOST) || result == static_cast<HRESULT>(DIERR_NOTEXCLUSIVEACQUIRED)) {
        return SUCCEEDED(force->device->Acquire()) && SUCCEEDED(force->effect->Start(1, 0));
    }
    return SUCCEEDED(result);
}
#endif
