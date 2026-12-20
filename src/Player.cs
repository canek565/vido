using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Threading;
using Microsoft.Win32;

// Windows media host. Vido passes a local file as a single argument.
internal static class Player {
    [STAThread]
    public static int Main(string[] args) {
        try {
            string path;
            if(args.Length == 1) path=args[0];
            else {
                var dialog=new OpenFileDialog {Title="Vido",Filter="Видео и музыка|*.mp4;*.mkv;*.webm;*.avi;*.mov;*.mp3;*.wav;*.m4a;*.ogg;*.flac"};
                if(dialog.ShowDialog()!=true) return 0;
                path=dialog.FileName;
            }
            if(!Path.IsPathRooted(path)||!File.Exists(path))throw new IOException("Файл недоступен.");
            var uri=new Uri(Path.GetFullPath(path));
            if(!uri.IsFile)throw new IOException("Нужен локальный файл.");
            using(var stream=typeof(Player).Assembly.GetManifestResourceStream("player.xaml")) {
                var w=(Window)XamlReader.Load(stream);
                w.Title="Vido • "+Path.GetFileName(path);
                var m=(MediaElement)w.FindName("media");
                var b=(Button)w.FindName("play");
                var seek=(Slider)w.FindName("seek");
                var volume=(Slider)w.FindName("audio");
                var clock=(TextBlock)w.FindName("clock");
                var full=(Button)w.FindName("full");
                bool playing=true,ended=false,failed=false;
                Action toggle=delegate {
                    if(failed)return;
                    if(playing){m.Pause();b.Content="Продолжить";}
                    else{if(ended){m.Position=TimeSpan.Zero;ended=false;}m.Play();b.Content="Пауза";}
                    playing=!playing;
                };
                Action fullscreen=delegate {
                    if(w.WindowStyle==WindowStyle.None){w.WindowState=WindowState.Normal;w.WindowStyle=WindowStyle.SingleBorderWindow;full.Content="На весь экран";}
                    else{w.WindowStyle=WindowStyle.None;w.WindowState=WindowState.Maximized;full.Content="В окно";}
                };
                Action<double> jump=delegate(double value) {
                    if(!m.NaturalDuration.HasTimeSpan)return;
                    var dest=Math.Max(0,Math.Min(value,m.NaturalDuration.TimeSpan.TotalSeconds));
                    if(ended){m.Play();m.Pause();}
                    m.Position=TimeSpan.FromSeconds(dest);ended=false;
                    if(!playing)b.Content="Продолжить";
                };
                b.Click+=delegate{toggle();};
                full.Click+=delegate{fullscreen();};
                m.MouseLeftButtonDown+=(o,e)=>{if(e.ClickCount==2)fullscreen();};
                w.PreviewKeyDown+=(o,e)=>{
                    switch(e.Key){
                    case Key.Space:toggle();break;
                    case Key.Left:jump(m.Position.TotalSeconds-5);break;
                    case Key.Right:jump(m.Position.TotalSeconds+5);break;
                    case Key.M:m.IsMuted=!m.IsMuted;volume.IsEnabled=!m.IsMuted;break;
                    case Key.F:fullscreen();break;
                    case Key.Escape:if(w.WindowStyle==WindowStyle.None)fullscreen();else w.Close();break;
                    default:return;
                    } e.Handled=true;
                };
                m.MediaEnded+=delegate{playing=false;ended=true;b.Content="Повторить";};
                m.MediaFailed+=delegate{failed=true;b.IsEnabled=false;clock.Text="Не удалось открыть файл. Проверьте кодек.";};
                m.MediaOpened+=delegate{if(m.NaturalDuration.HasTimeSpan)seek.Maximum=m.NaturalDuration.TimeSpan.TotalSeconds;};
                volume.ValueChanged+=delegate{m.Volume=volume.Value;};
                seek.AddHandler(UIElement.MouseLeftButtonUpEvent,new MouseButtonEventHandler((o,e)=>jump(seek.Value)),true);
                var t=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(180)};
                t.Tick+=delegate{
                    if(!failed&&m.NaturalDuration.HasTimeSpan){
                        if(!seek.IsMouseCaptureWithin)seek.Value=m.Position.TotalSeconds;
                        clock.Text=m.Position.ToString(@"hh\:mm\:ss")+"  /  "+m.NaturalDuration.TimeSpan.ToString(@"hh\:mm\:ss");
                    }
                };
                w.Loaded+=delegate{m.Volume=volume.Value;m.Source=uri;m.Play();t.Start();};
                w.Closed+=delegate{t.Stop();m.Close();};
                w.ShowDialog();
            }
            return 0;
        } catch(Exception e){MessageBox.Show(e.Message,"Vido");return 1;}
    }
}
