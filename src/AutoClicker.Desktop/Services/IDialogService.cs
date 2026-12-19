namespace AutoClicker.Desktop.Services;

public interface IDialogService
{
    Task<string?> PickHotkeyAsync(string currentHotkeyKey);
}
