// SPDX-License-Identifier: FSL-1.1-MIT
using System.IO.Compression;
using System.Net;
using System.Net.Sockets;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.Exporting;

/// <summary>
/// Shows a game for browsers on this device, before the author uploads it: browsers play none that
/// lies in a folder. Nobody else can reach it.
/// </summary>
public sealed class WebShow : IDisposable
{
    /// <summary>The same each time if it is free. Browsers keep what a player saved by the address.</summary>
    private const int Usual = 47_615;

    private readonly HttpListener listener;
    private volatile string file;

    private WebShow(HttpListener listener, string file, Uri address)
    {
        (this.listener, this.file, Address) = (listener, file, address);
        _ = Task.Run(AnswerAsync);
    }

    /// <summary>What the browser shall open.</summary>
    public Uri Address { get; }

    /// <param name="file">The zip file that was made for browsers.</param>
    public static WebShow Of(string file)
    {
        foreach (var port in new[] { Usual, 0, 0, 0 })
        {
            var address = $"http://127.0.0.1:{(port == 0 ? Free() : port)}/";
            var listener = new HttpListener();
            listener.Prefixes.Add(address);
            try
            {
                listener.Start();
                return new WebShow(listener, file, new Uri(address));
            }
            catch (Exception error) when (error is HttpListenerException or SocketException)
            {
                // Somebody else is there.
                listener.Close();
            }
        }
        throw new IOException(Words.Get("Export.NoShow"));
    }

    /// <summary>Another game at the same address.</summary>
    public void Show(string other) => file = other;

    public void Dispose() => listener.Close();

    private static int Free()
    {
        using var any = new TcpListener(IPAddress.Loopback, 0);
        any.Start();
        return ((IPEndPoint)any.LocalEndpoint).Port;
    }

    private static string KindOf(string name) => Path.GetExtension(name).ToUpperInvariant() switch
    {
        ".HTML" => "text/html; charset=utf-8",
        ".JS" => "text/javascript; charset=utf-8",
        ".CSS" => "text/css; charset=utf-8",
        ".WASM" => "application/wasm",
        ".TXT" => "text/plain; charset=utf-8",
        ".PNG" => "image/png",
        ".JPG" or ".JPEG" => "image/jpeg",
        ".WEBP" => "image/webp",
        ".SVG" => "image/svg+xml",
        _ => "application/octet-stream",
    };

    private async Task AnswerAsync()
    {
        while (true)
        {
            HttpListenerContext asked;
            try
            {
                asked = await listener.GetContextAsync();
            }
            catch (Exception error) when (error is HttpListenerException or ObjectDisposedException or InvalidOperationException)
            {
                if (listener.IsListening)
                {
                    continue;
                }
                return;
            }
            _ = GiveAsync(asked);
        }
    }

    private async Task GiveAsync(HttpListenerContext asked)
    {
        using var answer = asked.Response;
        try
        {
            var name = Uri.UnescapeDataString(asked.Request.Url?.AbsolutePath ?? "/")[1..];
            name = name.Length == 0 ? "index.html" : name;
            await using var zip = await ZipFile.OpenReadAsync(file);
            if (asked.Request.HttpMethod is not ("GET" or "HEAD"))
            {
                answer.StatusCode = (int)HttpStatusCode.MethodNotAllowed;
                return;
            }
            if (zip.GetEntry(name) is not { } entry)
            {
                answer.StatusCode = (int)HttpStatusCode.NotFound;
                return;
            }
            answer.ContentType = KindOf(name);
            answer.ContentLength64 = entry.Length;
            // The next game has the same address.
            answer.Headers["Cache-Control"] = "no-cache";
            if (asked.Request.HttpMethod == "GET")
            {
                await using var content = await entry.OpenAsync();
                await content.CopyToAsync(answer.OutputStream);
            }
        }
        catch (Exception error) when (error is IOException or HttpListenerException or InvalidDataException or UnauthorizedAccessException or InvalidOperationException)
        {
            // The browser went away, or the file did.
            Activity.Note(error);
            try
            {
                answer.StatusCode = (int)HttpStatusCode.InternalServerError;
            }
            catch (InvalidOperationException)
            {
                // It has begun already.
            }
        }
    }
}
