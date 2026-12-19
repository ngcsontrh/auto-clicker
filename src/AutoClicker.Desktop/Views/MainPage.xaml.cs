using AutoClicker.Desktop.Models;
using AutoClicker.Desktop.ViewModels;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace AutoClicker.Desktop.Views;

/// <summary>
/// The main content page displayed inside the application window.
/// </summary>
public sealed partial class MainPage : UserControl
{
    public MainPage(MainPageViewModel viewModel)
    {
        ViewModel = viewModel;
        InitializeComponent();
        Loaded += HandleLoaded;
        Unloaded += HandleUnloaded;
    }

    public MainPageViewModel ViewModel { get; }

    public LocalizedStrings Strings => ViewModel.Strings;

    private void HandleLoaded(object sender, RoutedEventArgs e)
    {
        ViewModel.Initialize();
        _ = StartButton.Focus(FocusState.Programmatic);
    }

    private void HandleUnloaded(object sender, RoutedEventArgs e)
    {
        Loaded -= HandleLoaded;
        Unloaded -= HandleUnloaded;
    }
}
